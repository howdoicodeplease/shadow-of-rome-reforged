//! Draft translations of `c_salvo_list` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSALVO_LIST::init` at `0x3edbf0` (404 bytes), from `c_salvo_list/3edbf0_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_3edbf0(g: &mut dyn Guest, this: u32, mode: u8) -> i32 {
    let mut m = Mem::new(g);
    init_3edbf0_body(&mut m, this, mode)
}

fn init_3edbf0_body(m: &mut Mem<'_>, this: u32, mut mode: u8) -> i32 {
    let mut ret: i32 = 0i32;
    let mut pTex_handle: u32 = 0u32;
    m.w_u8(this /* classSALVO_LIST::mRno0 */, 0u8);
    ret = 1i32;
    m.w_u8(this.wrapping_add(1 /* classSALVO_LIST::mRno1 */), 2u8);
    m.w_u8(this.wrapping_add(2 /* classSALVO_LIST::mSub_rno0 */), 0u8);
    m.w_u8(this.wrapping_add(3 /* classSALVO_LIST::mSub_rno1 */), 0u8);
    m.w_i32(this.wrapping_add(4 /* classSALVO_LIST::mFree0 */), 0i32);
    m.w_i32(this.wrapping_add(8 /* classSALVO_LIST::mFree1 */), 0i32);
    m.w_i32(this.wrapping_add(0xc /* classSALVO_LIST::mFree2 */), 0i32);
    m.w_i32(this.wrapping_add(0x10 /* classSALVO_LIST::mFree3 */), 0i32);
    m.w_i32(this.wrapping_add(0x14 /* classSALVO_LIST::mFree4 */), 0i32);
    m.w_u8(this.wrapping_add(0x18 /* classSALVO_LIST::m18 */), 0u8);
    m.w_u8(this.wrapping_add(0x19 /* classSALVO_LIST::m19 */), 0u8);
    m.w_u8(this.wrapping_add(off!(classSALVO_LIST, mMode)), mode);
    if !(mode != 0) {
        {
            let __t1: u32 = 0x503b40u32;
            let __t2: u16 = 10u16;
            let __t3: u32 = 0u32;
            let __t4: u32 = 0u32;
            let __t5: u8 = 255u8;
            let __t6: u32 = 0xfffffdu32;
            {
                let _ = m.call(
                    0x21e680,
                    &[
                        rt::sx(__t1),
                        __t2 as u64,
                        rt::sx(__t3),
                        rt::sx(__t4),
                        __t5 as u64,
                        rt::sx(__t6),
                    ],
                    &[],
                );
            }
        };
    } else {
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t7: u32 = 0x4ecd50u32;
            let __t8: u8 = 8u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t7), __t8 as u64], &[]);
            }
        };
        {
            let __t9: u32 = 0x4ecd50u32;
            let __t10: u8 = 8u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t9), __t10 as u64], &[]);
            }
        };
        {
            let __t11: u32 = 0x4bf9c0u32;
            let __t12: u32 = m.r_u32(0x5510f4u32);
            let __t13: u8 = 2u8;
            let __t14: u8 = 0u8;
            {
                let _ = m.call(
                    0x13ba00,
                    &[rt::sx(__t11), rt::sx(__t12), __t13 as u64, __t14 as u64],
                    &[],
                );
            }
        };
        pTex_handle = {
            let __t15: u32 = 0x4ecd50u32;
            let __t16: u8 = 8u8;
            let __t17: u32 = 0x223u32;
            (m.call(0x12f0a0, &[rt::sx(__t15), __t16 as u64, rt::sx(__t17)], &[])
                .0 as u32)
        };
        if (pTex_handle != 0) {
            {
                let __t18: u32 = 0x550148u32;
                let __t19: u32 = pTex_handle;
                {
                    let _ = m.call(0x335950, &[rt::sx(__t18), rt::sx(__t19)], &[]);
                }
            };
        } else {
            ret = 0i32;
        }
        {
            let __t20: u32 = 0x503b40u32;
            let __t21: u16 = 15u16;
            let __t22: u32 = 0u32;
            let __t23: u32 = 0u32;
            let __t24: u8 = 255u8;
            let __t25: u32 = 0xfffffdu32;
            {
                let _ = m.call(
                    0x21e680,
                    &[
                        rt::sx(__t20),
                        __t21 as u64,
                        rt::sx(__t22),
                        rt::sx(__t23),
                        __t24 as u64,
                        rt::sx(__t25),
                    ],
                    &[],
                );
            }
        };
    }
    {
        let __a = this.wrapping_add(off!(classSALVO_LIST, mComplete_flg));
        let __v = {
            let __t26: u32 = this;
            let __t27: u8 = mode;
            (m.call(0x3ec190, &[rt::sx(__t26), __t27 as u64], &[]).0 as u8)
        };
        m.w_u8(__a, __v);
    }
    if (ret != 0) {
        {
            let __t28: u32 = 0x7000400u32;
            let __t29: u32 = (this as u32);
            let __t30: u32 = 0x0u32;
            let __t31: u32 = 0u32;
            let __t32: i8 = 0i8;
            let __t33: u8 = 0u8;
            {
                let _ = m.call(
                    0x22ba60,
                    &[
                        rt::sx(__t28),
                        rt::sx(__t29),
                        rt::sx(__t30),
                        rt::sx(__t31),
                        __t32 as i64 as u64,
                        __t33 as u64,
                    ],
                    &[],
                );
            }
        };
    }
    return ret;
}

pub(super) fn run_3edbf0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(init_3edbf0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSALVO_LIST, mComplete_flg) == 0x1b);
    assert!(core::mem::offset_of!(sor_types::classSALVO_LIST, mMode) == 0x1a);
};
