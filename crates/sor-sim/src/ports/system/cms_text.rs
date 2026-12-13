//! Draft translations of `cms_text` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Cms_SetBgmVolume` at `0x27da90` (140 bytes), from `cms_text/27da90_Cms_SetBgmVolume.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_setbgmvolume_27da90(g: &mut dyn Guest, vol: u16) {
    let mut m = Mem::new(g);
    cms_setbgmvolume_27da90_body(&mut m, vol)
}

fn cms_setbgmvolume_27da90_body(m: &mut Mem<'_>, mut vol: u16) {
    let mut i: i32 = 0i32;
    m.w_u16(0x5246bau32, vol);
    {
        let __t1: u32 = m.r_u32(0x524668u32);
        {
            let _ = m.call(0x10ed20, &[rt::sx(__t1)], &[]);
        }
    };
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        if ({
            let __t2: u32 = 0x526960u32;
            let __t3: u32 = 0x50000u32;
            let __t4: i32 = 0i32;
            let __t5: u32 = 0x524670u32;
            let __t6: i32 = 76i32;
            let __t7: i32 = 0i32;
            let __t8: i32 = 0i32;
            let __t9: i32 = 0i32;
            let __t10: i32 = 0i32;
            (m.call(
                0x112c28,
                &[
                    rt::sx(__t2),
                    rt::sx(__t3),
                    __t4 as i64 as u64,
                    rt::sx(__t5),
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                    __t9 as i64 as u64,
                    __t10 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        } == 0i32)
        {
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    {
        let __t11: u32 = m.r_u32(0x524668u32);
        {
            let _ = m.call(0x10ed00, &[rt::sx(__t11)], &[]);
        }
    };
}

pub(super) fn run_27da90(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_setbgmvolume_27da90_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u16);
        (0, Ps2F32::ZERO)
    }
}

/// `Cms_MovieEnd` at `0x30fd70` (104 bytes), from `cms_text/Cms_MovieEnd.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_movieend_30fd70(g: &mut dyn Guest, mstr: u32) -> i32 {
    let mut m = Mem::new(g);
    cms_movieend_30fd70_body(&mut m, mstr)
}

fn cms_movieend_30fd70_body(m: &mut Mem<'_>, mut mstr: u32) -> i32 {
    let mut pData: u32 = 0u32;
    pData = (m.call(0x27e670, &[], &[]).0 as u32);
    {
        let __t1 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus));
        {
            let __a = __t1;
            let __v = (((m.r_u16(__t1) as i32) | 16i32) as u16);
            m.w_u16(__a, __v);
        }
    }
    m.w_u8(pData /* CMS_EE_SEND_DATA::field0 */, 0u8);
    m.w_u8(pData.wrapping_add(1 /* CMS_EE_SEND_DATA::field1 */), 16u8);
    {
        let __t2: i32 = 0x30000i32;
        let __t3: u32 = pData;
        let __t4: i32 = 16i32;
        let __t5: u32 = 0x4b1df0u32;
        let __t6: i32 = 4i32;
        {
            let _ = m.call(
                0x27e560,
                &[
                    __t2 as i64 as u64,
                    rt::sx(__t3),
                    __t4 as i64 as u64,
                    rt::sx(__t5),
                    __t6 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t7: u32 = pData;
        {
            let _ = m.call(0x27e620, &[rt::sx(__t7)], &[]);
        }
    };
    return (m.r_u32(0x4b1df0u32) as i32);
}

pub(super) fn run_30fd70(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            cms_movieend_30fd70_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrStatus) == 0xa);
};
