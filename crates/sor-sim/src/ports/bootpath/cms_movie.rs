//! `cms_movie` functions on the boot path (draft from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Cms_MovieDemux` at `0x30f820` (460 bytes), from `cms_movie/30f820_Cms_MovieDemux.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_moviedemux_30f820(g: &mut dyn Guest, mstr: u32, size: i32) -> i32 {
    let mut m = Mem::new(g);
    cms_moviedemux_30f820_body(&mut m, mstr, size)
}

fn cms_moviedemux_30f820_body(m: &mut Mem<'_>, mut mstr: u32, mut size: i32) -> i32 {
    let mut cnt: i32 = 0i32;
    let mut ret: i32 = 0i32;
    ret = (-1i32);
    if ({ let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxReqSize))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(4)); m.r_u32(__a) } == 0u32) {
        return ret;
    }
    if !({ let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxPermission))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32)); m.r_u8(__a) } != 0) {
        return ret;
    }
    if (((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffFull))) as i32) & 1i32.wrapping_shl((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32))) != 0) {
        return ret;
    }
    {
        let __t1 = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxReqSize))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(4));
        {
            let __a = __t1;
            let __v = (m.r_u32(__t1)).wrapping_sub((size as u32));
            m.w_u32(__a, __v);
        }
    }
    if (((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 24i32) != 0) {
        return 1i32;
    }
    if (size > 0i32) {
        ret = {
            cnt = {
                let __t2: u32 = mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */);
                let __t3: u32 = ((m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffAdr)))).wrapping_add({ let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(4)); m.r_u32(__a) })).wrapping_add(rt::div_u32((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize)))), 2u32));
                let __t4: i32 = size;
                let __t5: u32 = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffAdr)));
                let __t6: u32 = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize)));
                (m.call(0x10da80, &[rt::sx(__t2), rt::sx(__t3), __t4 as i64 as u64, rt::sx(__t5), rt::sx(__t6)], &[]).0 as i32)
            };
            let __t7: i32 = cnt;
            __t7
        };
        if (cnt < size) {
            {
                let __t8 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus));
                {
                    let __a = __t8;
                    let __v = (((m.r_u16(__t8) as i32) | 8i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            {
                let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(4));
                let __v = 0u32;
                m.w_u32(__a, __v);
            }
            {
                let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxPermission))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32));
                let __v = 0u8;
                m.w_u8(__a, __v);
            }
            {
                let __t9 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffFull));
                {
                    let __a = __t9;
                    let __v = (((m.r_u8(__t9) as i32) | ((1i32.wrapping_shl((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32)) as u8) as i32)) as u8);
                    m.w_u8(__a, __v);
                }
            }
            {
                let __t10 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo));
                {
                    let __a = __t10;
                    let __v = (((m.r_u8(__t10) as i32) ^ 1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
        } else {
            if ({
                {
                    let __t11 = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(4));
                    {
                        let __a = __t11;
                        let __v = (m.r_u32(__t11)).wrapping_add((cnt as u32));
                        m.w_u32(__a, __v);
                    }
                }
                let __t12: u32 = { let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(4)); m.r_u32(__a) };
                __t12
            } >= rt::div_u32(m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize))), 2u32)) {
                {
                    let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrLoadPermission))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32));
                    let __v = 1u8;
                    m.w_u8(__a, __v);
                }
                {
                    let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32).wrapping_mul(4));
                    let __v = 0u32;
                    m.w_u32(__a, __v);
                }
                {
                    let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxPermission))).wrapping_add((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32));
                    let __v = 0u8;
                    m.w_u8(__a, __v);
                }
                {
                    let __t13 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffFull));
                    {
                        let __a = __t13;
                        let __v = (((m.r_u8(__t13) as i32) | ((1i32.wrapping_shl((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo))) as u32)) as u8) as i32)) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __t14 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo));
                    {
                        let __a = __t14;
                        let __v = (((m.r_u8(__t14) as i32) ^ 1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
        }
    }
    return ret;
}

pub(super) fn run_30f820(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(cms_moviedemux_30f820_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i32) as u32), Ps2F32::ZERO)
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuffFull) == 0x108);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo) == 0x109);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxCnt) == 0x10c);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxPermission) == 0x10a);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxReqSize) == 0x114);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrBuffAdr) == 0x18);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrBuffSize) == 0x20);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrLoadPermission) == 0x12);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrStatus) == 0xa);
};

