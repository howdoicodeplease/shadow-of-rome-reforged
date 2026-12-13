//! Draft translations of `cms_movie` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Cms_MovieStream` at `0x30e6d0` (1404 bytes), from `cms_movie/30e6d0_Cms_MovieStream.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_moviestream_30e6d0(g: &mut dyn Guest, mstr: u32) {
    let mut m = Mem::new(g);
    cms_moviestream_30e6d0_body(&mut m, mstr)
}

fn cms_moviestream_30e6d0_body(m: &mut Mem<'_>, mut mstr: u32) {
    let mut handle: u32 = 0u32;
    let mut cnt: i32 = 0i32;
    let mut adr: u32 = 0u32;
    handle = mstr;
    's0: {
        let __entry: usize =
            match (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0))) as i32) {
                0i32 => 0,
                1i32 => 1,
                2i32 => 2,
                3i32 => 3,
                4i32 => 4,
                5i32 => 5,
                6i32 => 6,
                _ => 7,
            };
        if __entry <= 0 {
            m.w_u16(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus)),
                0u16,
            );
            break 's0;
        }
        if __entry <= 1 {
            m.w_u8(mstr.wrapping_add(1 /* CMS_MOVIE_STREAM::m1 */), 1u8);
            if (m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrFileID))) < 0i32) {
                if !({
                    let __t1: i32 = 2i32;
                    let __t2: u32 = handle;
                    let __t3: i32 = (-1i32);
                    let __t4: u32 =
                        mstr.wrapping_add(0x28 /* CMS_MOVIE_STREAM::CmsStrFileName */);
                    let __t5: i32 = 0i32;
                    (m.call(
                        0x2812e0,
                        &[
                            __t1 as i64 as u64,
                            rt::sx(__t2),
                            __t3 as i64 as u64,
                            rt::sx(__t4),
                            __t5 as i64 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    break 's0;
                }
            } else {
                if !({
                    let __t6: i32 = 2i32;
                    let __t7: u32 = handle;
                    let __t8: i32 =
                        m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrFileID)));
                    let __t9: u32 = 0x0u32;
                    let __t10: i32 =
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrImageBank))) as i32);
                    (m.call(
                        0x2812e0,
                        &[
                            __t6 as i64 as u64,
                            rt::sx(__t7),
                            __t8 as i64 as u64,
                            rt::sx(__t9),
                            __t10 as i64 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    break 's0;
                }
            }
            m.w_i32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieFrameCnt)),
                (-1i32),
            );
            m.w_i8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureDecCnt)),
                0i8,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureBuffNo)),
                0u8,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo)),
                0u8,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt)),
                0u32,
            );
            m.w_u32(
                (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt))).wrapping_add(4),
                0u32,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxReqSize)),
                0u32,
            );
            m.w_u32(
                (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxReqSize))).wrapping_add(4),
                0u32,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxPermission)),
                1u8,
            );
            m.w_u8(
                (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxPermission)))
                    .wrapping_add(1),
                1u8,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAFlag)),
                0u8,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo)),
                0u8,
            );
            m.w_i32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize)),
                0i32,
            );
            m.w_i32(
                (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize))).wrapping_add(4),
                0i32,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAPermission)),
                0u8,
            );
            m.w_u8(
                (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAPermission))).wrapping_add(1),
                0u8,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMANext)),
                0u32,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffFull)),
                0u8,
            );
            m.w_i32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDecodeSize)),
                0i32,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMDemuxOfst)),
                0u32,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMDemuxCnt)),
                0u32,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMSendOfst)),
                0u32,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMDMACnt)),
                0u32,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMBuffNo)),
                0u8,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMPlayCnt)),
                0u32,
            );
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBgmDecBuffNo)),
                0u8,
            );
            let _ = {
                let __t11: u32 = mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */);
                (m.call(0x109928, &[rt::sx(__t11)], &[]).0 as i32)
            };
            m.w_i32(0x4b1de8u32, 0i32);
            {
                let _ = m.call(0x118da0, &[], &[]);
            };
            {
                let __a = 0x1000f590u32;
                let __v = (m.r_u32(0x1000f590u32) | 0x10000u32);
                m.w_u32(__a, __v);
            }
            m.w_u32(0x1000b400u32, 1u32);
            {
                let __a = 0x1000f590u32;
                let __v = (m.r_u32(0x1000f590u32) & 0xfffeffffu32);
                m.w_u32(__a, __v);
            }
            {
                let _ = m.call(0x118df0, &[], &[]);
            };
            m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 2u8);
            {
                let __t12 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus));
                {
                    let __a = __t12;
                    let __v = (((m.r_u16(__t12) as i32) | 1i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrLoadPermission)),
                0u8,
            );
            m.w_u8(
                (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrLoadPermission))).wrapping_add(1),
                0u8,
            );
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrSectIdx)),
                0u32,
            );
            m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf)), 0u8);
            cnt = (rt::div_u32(
                m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize))),
                0x800u32,
            ) as i32);
            if !({
                let __t13: u32 = m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */));
                let __t14: u32 = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffAdr)));
                let __t15: u32 = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrSectIdx)));
                let __t16: u16 = (cnt as u16);
                (m.call(
                    0x281140,
                    &[rt::sx(__t13), rt::sx(__t14), rt::sx(__t15), __t16 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
            {
                break 's0;
            }
            {
                let __a = (m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */)))
                    .wrapping_add(2 /* CMS_LOAD_HANDLE::status */);
                let __v = 1i8;
                m.w_i8(__a, __v);
            }
            {
                let __t17 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrSectIdx));
                {
                    let __a = __t17;
                    let __v = (m.r_u32(__t17)).wrapping_add((cnt as u32));
                    m.w_u32(__a, __v);
                }
            }
            {
                let __t18: i32 = 1i32;
                let __t19: i32 = 1i32;
                let __t20: i32 =
                    m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBgmSPUBuff)));
                let __t21: i32 =
                    m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBgmSPUBuffSize)));
                {
                    let _ = m.call(
                        0x281730,
                        &[
                            __t18 as i64 as u64,
                            __t19 as i64 as u64,
                            __t20 as i64 as u64,
                            __t21 as i64 as u64,
                        ],
                        &[],
                    );
                }
            };
        }
        if __entry <= 2 {
            if ({
                let __t22: u32 = m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */));
                cms_moviestream_30e6d0__cms_loadcheck(m, __t22)
            } < 0i32)
            {
                break 's0;
            }
            if ({
                let __t23: u32 = m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */));
                cms_moviestream_30e6d0__cms_loadcheck(m, __t23)
            } != 0)
            {
                break 's0;
            }
            let _ = {
                let __t24: u32 = handle;
                (m.call(0x281290, &[rt::sx(__t24)], &[]).0 as i32)
            };
            m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 3u8);
            m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno1)), 0u8);
            {
                let __t25 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus));
                {
                    let __a = __t25;
                    let __v = (((m.r_u16(__t25) as i32) | 2i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            {
                let __a = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxReqSize));
                let __v = rt::div_u32(
                    m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize))),
                    2u32,
                );
                m.w_u32(__a, __v);
            }
            let _ = {
                let __t26: u32 = mstr;
                let __t27: i32 = (rt::div_u32(
                    m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize))),
                    2u32,
                ) as i32);
                (m.call(0x30f820, &[rt::sx(__t26), __t27 as i64 as u64], &[])
                    .0 as i32)
            };
            {
                let __t28: u32 = mstr;
                {
                    let _ = m.call(0x30f5d0, &[rt::sx(__t28)], &[]);
                }
            };
            m.w_u8(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo)),
                1u8,
            );
            let _ = {
                let __t29: u32 = mstr;
                let __t30: u32 =
                    m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureBuff)));
                let __t31: i32 = (rt::div_u32(
                    rt::div_u32(
                        m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureBuffSize))),
                        4u32,
                    ),
                    0x100u32,
                ) as i32);
                (m.call(
                    0x30f9f0,
                    &[rt::sx(__t29), rt::sx(__t30), __t31 as i64 as u64],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureWidth));
                let __v = (rt::div_s32(
                    m.r_i32(
                        (mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */))
                            .wrapping_add(off!(sceMpeg, width)),
                    ),
                    16i32,
                ) as u8);
                m.w_u8(__a, __v);
            }
            {
                let __a = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureHeight));
                let __v = (rt::div_s32(
                    m.r_i32(
                        (mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */))
                            .wrapping_add(off!(sceMpeg, height)),
                    ),
                    16i32,
                ) as u8);
                m.w_u8(__a, __v);
            }
            break 's0;
        }
        if __entry <= 3 {
            if !(((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 4i32)
                != 0)
            {
                break 's0;
            }
            m.w_u8(mstr.wrapping_add(1 /* CMS_MOVIE_STREAM::m1 */), 0u8);
            m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 4u8);
            {
                let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxReqSize)))
                    .wrapping_add(4);
                let __v = rt::div_u32(
                    m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize))),
                    2u32,
                );
                m.w_u32(__a, __v);
            }
            m.w_u32(
                (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt))).wrapping_add(4),
                0u32,
            );
            m.w_u8(0x4b1de4u32, 0u8);
        }
        if __entry <= 4 {
            if (((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 16i32)
                != 0)
            {
                m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 6u8);
                m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno1)), 0u8);
                {
                    let __t32 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf));
                    {
                        let __a = __t32;
                        let __v = (((m.r_u8(__t32) as i32) ^ 1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                break 's0;
            }
            if !({
                let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrLoadPermission)))
                    .wrapping_add(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf))) as u32),
                    );
                m.r_u8(__a)
            } != 0)
            {
                break 's0;
            }
            {
                let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrLoadPermission)))
                    .wrapping_add(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf))) as u32),
                    );
                let __v = 0u8;
                m.w_u8(__a, __v);
            }
            if (m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrFileID))) < 0i32) {
                if !({
                    let __t33: i32 = 2i32;
                    let __t34: u32 = handle;
                    let __t35: i32 = (-1i32);
                    let __t36: u32 =
                        mstr.wrapping_add(0x28 /* CMS_MOVIE_STREAM::CmsStrFileName */);
                    let __t37: i32 = 0i32;
                    (m.call(
                        0x2812e0,
                        &[
                            __t33 as i64 as u64,
                            rt::sx(__t34),
                            __t35 as i64 as u64,
                            rt::sx(__t36),
                            __t37 as i64 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    break 's0;
                }
            } else {
                if !({
                    let __t38: i32 = 2i32;
                    let __t39: u32 = handle;
                    let __t40: i32 =
                        m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrFileID)));
                    let __t41: u32 = 0x0u32;
                    let __t42: i32 =
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrImageBank))) as i32);
                    (m.call(
                        0x2812e0,
                        &[
                            __t38 as i64 as u64,
                            rt::sx(__t39),
                            __t40 as i64 as u64,
                            rt::sx(__t41),
                            __t42 as i64 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    break 's0;
                }
            }
            m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 5u8);
            cnt = (rt::div_u32(
                m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize))),
                2u32,
            ) as i32);
            adr = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffAdr)));
            if (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf))) != 0) {
                adr = adr.wrapping_add((cnt as u32));
            }
            let _ = {
                let __t43: u32 = m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */));
                let __t44: u32 = adr;
                let __t45: u32 = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrSectIdx)));
                let __t46: u16 = (rt::div_s32(cnt, 0x800i32) as u16);
                (m.call(
                    0x281140,
                    &[rt::sx(__t43), rt::sx(__t44), rt::sx(__t45), __t46 as u64],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = (m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */)))
                    .wrapping_add(2 /* CMS_LOAD_HANDLE::status */);
                let __v = 1i8;
                m.w_i8(__a, __v);
            }
            {
                let __t47 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrSectIdx));
                {
                    let __a = __t47;
                    let __v = (m.r_u32(__t47)).wrapping_add((rt::div_s32(cnt, 0x800i32) as u32));
                    m.w_u32(__a, __v);
                }
            }
            break 's0;
        }
        if __entry <= 5 {
            if ({
                let __t48: u32 = m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */));
                cms_moviestream_30e6d0__cms_loadcheck(m, __t48)
            } < 0i32)
            {
                break 's0;
            }
            if ({
                let __t49: u32 = m.r_u32(mstr.wrapping_add(4 /* CMS_MOVIE_STREAM::handle */));
                cms_moviestream_30e6d0__cms_loadcheck(m, __t49)
            } != 0)
            {
                break 's0;
            }
            if (((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 16i32)
                != 0)
            {
                m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 6u8);
                m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno1)), 0u8);
                {
                    let __t50 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf));
                    {
                        let __a = __t50;
                        let __v = (((m.r_u8(__t50) as i32) ^ 1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                let _ = {
                    let __t51: u32 = handle;
                    (m.call(0x281290, &[rt::sx(__t51)], &[]).0 as i32)
                };
                break 's0;
            }
            {
                let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxReqSize)))
                    .wrapping_add(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf))) as u32)
                            .wrapping_mul(4),
                    );
                let __v = rt::div_u32(
                    m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize))),
                    2u32,
                );
                m.w_u32(__a, __v);
            }
            {
                let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxCnt)))
                    .wrapping_add(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf))) as u32)
                            .wrapping_mul(4),
                    );
                let __v = 0u32;
                m.w_u32(__a, __v);
            }
            if (((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 24i32)
                != 0)
            {
                m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 6u8);
            } else {
                m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 4u8);
            }
            m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno1)), 0u8);
            {
                let __t52 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrCurBuf));
                {
                    let __a = __t52;
                    let __v = (((m.r_u8(__t52) as i32) ^ 1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            let _ = {
                let __t53: u32 = handle;
                (m.call(0x281290, &[rt::sx(__t53)], &[]).0 as i32)
            };
            break 's0;
        }
        if __entry <= 6 {
            if (((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 16i32)
                != 0)
            {
                m.w_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrRno0)), 0u8);
                m.w_u16(
                    mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus)),
                    0u16,
                );
            }
            break 's0;
        }
    }
    if (m.r_u8(0x524667u32) != 0) {
        let _ = {
            let __t54: u32 = mstr;
            let __t55: i32 = 0x18000i32;
            (m.call(0x30f820, &[rt::sx(__t54), __t55 as i64 as u64], &[])
                .0 as i32)
        };
        {
            let __t56: u32 = mstr;
            {
                let _ = m.call(0x30eef0, &[rt::sx(__t56)], &[]);
            }
        };
    }
}

fn cms_moviestream_30e6d0__cms_loadcheck(m: &mut Mem<'_>, mut h: u32) -> i32 {
    if ((h as u32) == 0u32) {
        return 1i32;
    }
    if ((m.r_i8(h.wrapping_add(2 /* CMS_LOAD_HANDLE::status */)) as i32) < 0i32) {
        return (-1i32);
    }
    return (((m.r_i8(h.wrapping_add(2 /* CMS_LOAD_HANDLE::status */)) as i32) != 3i32) as i32);
}

pub(super) fn run_30e6d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_moviestream_30e6d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMBuffNo) == 0x13e);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMDMACnt) == 0x160);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMDemuxCnt) == 0x15c);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMDemuxOfst) == 0x158);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMPlayCnt) == 0x164);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMSendOfst) == 0x138);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBgmDecBuffNo) == 0x13d);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBgmSPUBuff) == 0x16c);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBgmSPUBuffSize) == 0x170);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuffFull) == 0x108);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMAFlag) == 0x104);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMANext) == 0x100);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMAPermission) == 0x106);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMAReqSize) == 0xf8);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMASendBufNo) == 0x105);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDecodeSize) == 0xe8);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxBuffNo) == 0x109);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxCnt) == 0x10c);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxPermission) == 0x10a);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxReqSize) == 0x114);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieFrameCnt) == 0xe4);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureBuff) == 0x124);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureBuffNo) == 0x130);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureBuffSize) == 0x128);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureDecCnt) == 0x12f);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureHeight) == 0x12d);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureWidth) == 0x12c);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrBuffAdr) == 0x18);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrBuffSize) == 0x20);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrCurBuf) == 0x11);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrFileID) == 0x24);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrImageBank) == 0x10);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrLoadPermission) == 0x12);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrRno0) == 0xc);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrRno1) == 0xd);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrSectIdx) == 0x14);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrStatus) == 0xa);
    assert!(core::mem::offset_of!(sor_types::sceMpeg, height) == 0x4);
    assert!(core::mem::offset_of!(sor_types::sceMpeg, width) == 0x0);
};

/// `CmsMpegNodata` at `0x30ede0` (168 bytes), from `cms_movie/30ede0_CmsMpegNodata.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cmsmpegnodata_30ede0(g: &mut dyn Guest, pMpeg: u32, pData: u32, mstr: u32) {
    let mut m = Mem::new(g);
    cmsmpegnodata_30ede0_body(&mut m, pMpeg, pData, mstr)
}

fn cmsmpegnodata_30ede0_body(m: &mut Mem<'_>, mut pMpeg: u32, mut pData: u32, mut mstr: u32) {
    let mut flag: bool = false;
    m.w_u8(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAFlag)),
        0u8,
    );
    flag = !(((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffFull))) as i32)
        & 1i32.wrapping_shl(
            (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo))) as u32),
        ))
        != 0);
    if flag {
        'l0: loop {
            m.step();
            'c0: {
                {
                    let __t1: u32 = m.r_u32(0x524658u32);
                    {
                        let _ = m.call(0x10ed20, &[rt::sx(__t1)], &[]);
                    }
                };
                {
                    let _ = m.call(0x27fd80, &[], &[]);
                };
                {
                    let __t2: u32 = m.r_u32(0x524658u32);
                    {
                        let _ = m.call(0x10ed00, &[rt::sx(__t2)], &[]);
                    }
                };
                if (((m.r_u16(mstr.wrapping_add(0xa /* CMS_MOVIE_STREAM::mStatus */)) as i32)
                    & 24i32)
                    != 0i32)
                {
                    break 'l0;
                }
            }
            if !(!(((m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffFull)))
                as i32)
                & 1i32.wrapping_shl(
                    (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo)))
                        as u32),
                ))
                != 0))
            {
                break;
            }
        }
    }
    {
        let __t3: u32 = mstr;
        {
            let _ = m.call(0x30f5d0, &[rt::sx(__t3)], &[]);
        }
    };
}

pub(super) fn run_30ede0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cmsmpegnodata_30ede0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuffFull) == 0x108);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMAFlag) == 0x104);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMASendBufNo) == 0x105);
};

/// `CmsMpegError` at `0x30ee90` (84 bytes), from `cms_movie/30ee90_CmsMpegError.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cmsmpegerror_30ee90(g: &mut dyn Guest, mpeg: u32, cb: u32, str: u32) -> i32 {
    let mut m = Mem::new(g);
    cmsmpegerror_30ee90_body(&mut m, mpeg, cb, str)
}

fn cmsmpegerror_30ee90_body(m: &mut Mem<'_>, mut mpeg: u32, mut cb: u32, mut str: u32) -> i32 {
    {
        let __t1: u32 = 0x4a0fe0u32;
        let __t2: i32 = m.r_i32(cb.wrapping_add(4));
        {
            let _ = m.call(0x126f60, &[rt::sx(__t1), __t2 as i64 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4a1000u32;
        let __t4: u32 = mpeg;
        let __t5: u32 = str;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t3), rt::sx(__t4), rt::sx(__t5)], &[]);
        }
    };
    return 1i32;
}

pub(super) fn run_30ee90(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cmsmpegerror_30ee90_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `Cms_MovieBGMSend` at `0x30eef0` (556 bytes), from `cms_movie/30eef0_Cms_MovieBGMSend.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_moviebgmsend_30eef0(g: &mut dyn Guest, mstr: u32) {
    let mut m = Mem::new(g);
    cms_moviebgmsend_30eef0_body(&mut m, mstr)
}

fn cms_moviebgmsend_30eef0_body(m: &mut Mem<'_>, mut mstr: u32) {
    let mut cnt: u32 = 0u32;
    let mut data: u32 = 0u32;
    let mut ptr: u32 = 0u32;
    let mut pData: u32 = 0u32;
    if (((m.r_u32(mstr.wrapping_add(0x15c /* CMS_MOVIE_STREAM::CmsMovieBgmTotal */)) != 0)
        && (m.r_u32(mstr.wrapping_add(0x174 /* CMS_MOVIE_STREAM::CmsMovieBgmSizeRest */))
            < 0x800u32))
        && (m.r_u32(mstr.wrapping_add(0x15c /* CMS_MOVIE_STREAM::CmsMovieBgmTotal */))
            == m.r_u32(mstr.wrapping_add(0x174 /* CMS_MOVIE_STREAM::CmsMovieBgmSizeRest */))))
    {
        m.w_u32(
            mstr.wrapping_add(0x15c /* CMS_MOVIE_STREAM::CmsMovieBgmTotal */),
            0x800u32,
        );
    }
    if (m.r_u32(mstr.wrapping_add(0x15c /* CMS_MOVIE_STREAM::CmsMovieBgmTotal */)) < 0x800u32) {
        return;
    }
    cnt = (m.r_u32(mstr.wrapping_add(0x15c /* CMS_MOVIE_STREAM::CmsMovieBgmTotal */))
        & 0xfffff800u32);
    if !(cnt != 0) {
        return;
    }
    ptr = (m.r_u32(mstr.wrapping_add(0x150 /* CMS_MOVIE_STREAM::CmsMovieBgmBuff */)))
        .wrapping_add(m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMSendOfst))));
    data =
        ((m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMSendOfst)))).wrapping_add({
            let __a = 0x524670u32.wrapping_add(
                (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrId))) as u32)
                    .wrapping_mul(4),
            );
            m.r_u32(__a)
        }) as u32);
    if ((data.wrapping_add(cnt) as u32)
        >= ({
            let __a = 0x524670u32.wrapping_add(
                (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrId))) as u32)
                    .wrapping_mul(4),
            );
            m.r_u32(__a)
        })
        .wrapping_add(
            ({
                let __a = 0x524690u32.wrapping_add(
                    (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrId))) as u32)
                        .wrapping_mul(4),
                );
                m.r_u32(__a)
            })
            .wrapping_mul(4u32),
        ))
    {
        cnt = (({
            let __a = 0x524670u32.wrapping_add(
                (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrId))) as u32)
                    .wrapping_mul(4),
            );
            m.r_u32(__a)
        })
        .wrapping_add(
            ({
                let __a = 0x524690u32.wrapping_add(
                    (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrId))) as u32)
                        .wrapping_mul(4),
                );
                m.r_u32(__a)
            })
            .wrapping_mul(4u32),
        ))
        .wrapping_sub((data as u32));
    }
    {
        let __t1: u32 = ptr;
        let __t2: u32 = ptr.wrapping_add(cnt);
        {
            let _ = m.call(0x10f5d8, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
    m.w_u32(
        (mstr.wrapping_add(0xd0 /* CMS_MOVIE_STREAM::CmsMovieBgmDma */))
            .wrapping_add(off!(sceSifDmaData, data)),
        (ptr as u32),
    );
    m.w_u32(
        (mstr.wrapping_add(0xd0 /* CMS_MOVIE_STREAM::CmsMovieBgmDma */))
            .wrapping_add(off!(sceSifDmaData, addr)),
        (data as u32),
    );
    m.w_u32(
        (mstr.wrapping_add(0xd0 /* CMS_MOVIE_STREAM::CmsMovieBgmDma */))
            .wrapping_add(off!(sceSifDmaData, size)),
        cnt,
    );
    m.w_u32(
        (mstr.wrapping_add(0xd0 /* CMS_MOVIE_STREAM::CmsMovieBgmDma */))
            .wrapping_add(off!(sceSifDmaData, mode)),
        0u32,
    );
    {
        let __a = mstr.wrapping_add(0xe0 /* CMS_MOVIE_STREAM::CmsMovieBgmDid */);
        let __v = {
            let __t3: u32 = mstr.wrapping_add(0xd0 /* CMS_MOVIE_STREAM::CmsMovieBgmDma */);
            let __t4: i32 = 1i32;
            (m.call(0x10f0a0, &[rt::sx(__t3), __t4 as i64 as u64], &[]).0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __t5 = mstr.wrapping_add(0x15c /* CMS_MOVIE_STREAM::CmsMovieBgmTotal */);
        {
            let __a = __t5;
            let __v = (m.r_u32(__t5)).wrapping_sub(cnt);
            m.w_u32(__a, __v);
        }
    }
    if ({
        {
            let __t6 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMSendOfst));
            {
                let __a = __t6;
                let __v = (m.r_u32(__t6)).wrapping_add(cnt);
                m.w_u32(__a, __v);
            }
        }
        let __t7: u32 = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMSendOfst)));
        __t7
    } >= m.r_u32(mstr.wrapping_add(0x154 /* CMS_MOVIE_STREAM::CmsMovieBgmBuffSize */)))
    {
        {
            let __t8 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMSendOfst));
            {
                let __a = __t8;
                let __v = (m.r_u32(__t8)).wrapping_sub(
                    m.r_u32(mstr.wrapping_add(0x154 /* CMS_MOVIE_STREAM::CmsMovieBgmBuffSize */)),
                );
                m.w_u32(__a, __v);
            }
        }
    }
    pData = (m.call(0x27e670, &[], &[]).0 as u32);
    {
        let __a = pData /* CMS_EE_SEND_DATA::m0 */;
        let __v = m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrId)));
        m.w_u8(__a, __v);
    }
    m.w_u8(pData.wrapping_add(1 /* CMS_EE_SEND_DATA::m1 */), 15u8);
    m.w_i32(
        pData.wrapping_add(4 /* CMS_EE_SEND_DATA::m4 */),
        (cnt as i32),
    );
    {
        let __t9: u32 = 0x30000u32;
        let __t10: u32 = pData;
        let __t11: i32 = 16i32;
        let __t12: u32 = 0x0u32;
        let __t13: i32 = 0i32;
        {
            let _ = m.call(
                0x27e560,
                &[
                    rt::sx(__t9),
                    rt::sx(__t10),
                    __t11 as i64 as u64,
                    rt::sx(__t12),
                    __t13 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t14: u32 = pData;
        {
            let _ = m.call(0x27e620, &[rt::sx(__t14)], &[]);
        }
    };
    {
        let __t15 = mstr.wrapping_add(0x174 /* CMS_MOVIE_STREAM::CmsMovieBgmSizeRest */);
        {
            let __a = __t15;
            let __v = (m.r_u32(__t15)).wrapping_sub(cnt);
            m.w_u32(__a, __v);
        }
    }
    if !(m.r_u8(mstr.wrapping_add(0x13c /* CMS_MOVIE_STREAM::CmsMovieBgmPlay */)) != 0) {
        pData = (m.call(0x27e670, &[], &[]).0 as u32);
        m.w_u8(
            mstr.wrapping_add(0x13c /* CMS_MOVIE_STREAM::CmsMovieBgmPlay */),
            1u8,
        );
        m.w_u8(pData /* CMS_EE_SEND_DATA::m0 */, 0u8);
        m.w_u8(pData.wrapping_add(1 /* CMS_EE_SEND_DATA::m1 */), 14u8);
        {
            let __a = pData.wrapping_add(2 /* CMS_EE_SEND_DATA::m2 */);
            let __v =
                (m.r_u8(mstr.wrapping_add(0x143 /* CMS_MOVIE_STREAM::CmsMovieBgmCh */)) as u16);
            m.w_u16(__a, __v);
        }
        {
            let __a = pData.wrapping_add(4 /* CMS_EE_SEND_DATA::m4 */);
            let __v = (m.r_u32(
                (mstr.wrapping_add(0xd0 /* CMS_MOVIE_STREAM::CmsMovieBgmDma */))
                    .wrapping_add(off!(sceSifDmaData, size)),
            ) as i32);
            m.w_i32(__a, __v);
        }
        {
            let __a = pData.wrapping_add(8 /* CMS_EE_SEND_DATA::m8 */);
            let __v =
                (m.r_u32(mstr.wrapping_add(0x168 /* CMS_MOVIE_STREAM::CmsMovieBgmSize */)) as i32);
            m.w_i32(__a, __v);
        }
        {
            let __t16: u32 = 0x30000u32;
            let __t17: u32 = pData;
            let __t18: i32 = 16i32;
            let __t19: u32 = 0x0u32;
            let __t20: i32 = 0i32;
            {
                let _ = m.call(
                    0x27e560,
                    &[
                        rt::sx(__t16),
                        rt::sx(__t17),
                        __t18 as i64 as u64,
                        rt::sx(__t19),
                        __t20 as i64 as u64,
                    ],
                    &[],
                );
            }
        };
        {
            let __t21: u32 = pData;
            {
                let _ = m.call(0x27e620, &[rt::sx(__t21)], &[]);
            }
        };
        {
            let __t22: u32 = mstr;
            let __t23: u16 =
                (m.r_u32(mstr.wrapping_add(0x144 /* CMS_MOVIE_STREAM::CmsMovieBgmVol */)) as u16);
            cms_moviebgmsend_30eef0__cms_moviesetvolume(m, __t22, __t23)
        };
    }
}

fn cms_moviebgmsend_30eef0__cms_moviesetvolume(m: &mut Mem<'_>, mut p: u32, mut vol: u16) {
    let mut buf: u32 = 0u32;
    buf = (m.call(0x27e670, &[], &[]).0 as u32);
    m.w_u32(
        p.wrapping_add(0x144 /* CMS_MOVIE_STREAM::CmsMovieBgmVol */),
        (((vol as i32) & 0xffffi32) as u32),
    );
    {
        let __a = buf /* CMS_EE_SEND_DATA::m0 */;
        let __v = m.r_u8(p.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrId)));
        m.w_u8(__a, __v);
    }
    m.w_u8(buf.wrapping_add(1 /* CMS_EE_SEND_DATA::m1 */), 17u8);
    m.w_u16(buf.wrapping_add(2 /* CMS_EE_SEND_DATA::m2 */), vol);
    {
        let __t1: u32 = 0x30000u32;
        let __t2: u32 = buf;
        let __t3: i32 = 16i32;
        let __t4: u32 = 0x0u32;
        let __t5: i32 = 0i32;
        {
            let _ = m.call(
                0x27e560,
                &[
                    rt::sx(__t1),
                    rt::sx(__t2),
                    __t3 as i64 as u64,
                    rt::sx(__t4),
                    __t5 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t6: u32 = buf;
        {
            let _ = m.call(0x27e620, &[rt::sx(__t6)], &[]);
        }
    };
}

pub(super) fn run_30eef0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_moviebgmsend_30eef0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMSendOfst) == 0x138);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrId) == 0x8);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, addr) == 0x4);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, data) == 0x0);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, mode) == 0xc);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, size) == 0x8);
};

/// `Cms_MovieDMA4Req` at `0x30f5d0` (580 bytes), from `cms_movie/30f5d0_Cms_MovieDMA4Req.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_moviedma4req_30f5d0(g: &mut dyn Guest, mstr: u32) {
    let mut m = Mem::new(g);
    cms_moviedma4req_30f5d0_body(&mut m, mstr)
}

fn cms_moviedma4req_30f5d0_body(m: &mut Mem<'_>, mut mstr: u32) {
    let mut buff: u32 = 0u32;
    let mut cnt: i32 = 0i32;
    let mut size: u32 = 0u32;
    {
        let _ = m.call(0x118da0, &[], &[]);
    };
    buff = (m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuff))))
        .wrapping_add(m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMANext))));
    size = (rt::div_s32(
        {
            let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize))).wrapping_add(
                (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo))) as u32)
                    .wrapping_mul(4),
            );
            m.r_i32(__a)
        },
        16i32,
    ) as u32);
    if (((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 8i32) != 0) {
        cnt = (16i32.wrapping_sub({
            let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize))).wrapping_add(
                (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo))) as u32)
                    .wrapping_mul(4),
            );
            m.r_i32(__a)
        }) & 15i32);
        if (cnt != 0) {
            size = size.wrapping_add(1u32);
            let _ = {
                let __t1: u32 =
                    buff.wrapping_add(
                        ({
                            let __a = (mstr
                                .wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize)))
                            .wrapping_add(
                                (m.r_u8(
                                    mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo)),
                                ) as u32)
                                    .wrapping_mul(4),
                            );
                            m.r_i32(__a)
                        } as u32),
                    );
                let __t2: i32 = 0i32;
                let __t3: u32 = (cnt as u32);
                (m.call(
                    0x125d58,
                    &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
                    &[],
                )
                .0 as u32)
            };
            {
                let __t4 = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize)))
                    .wrapping_add(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo)))
                            as u32)
                            .wrapping_mul(4),
                    );
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(cnt);
                    m.w_i32(__a, __v);
                }
            }
        }
    } else {
        if (size > 1u32) {
            size = size.wrapping_sub(1u32);
        }
    }
    {
        let __t5: i32 = 0i32;
        {
            let _ = m.call(0x10ef60, &[__t5 as i64 as u64], &[]);
        }
    };
    m.w_u8(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAFlag)),
        1u8,
    );
    m.w_u32(0x1000b420u32, size);
    m.w_u32(0x1000b410u32, ((buff as u32) & 0xfffffffu32));
    {
        let __a = 0x1000f590u32;
        let __v = (m.r_u32(0x1000f590u32) | 0x10000u32);
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x1000b400u32;
        let __v = (m.r_u32(0x1000b400u32) | 0x100u32);
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x1000f590u32;
        let __v = (m.r_u32(0x1000f590u32) & 0xfffeffffu32);
        m.w_u32(__a, __v);
    }
    if (size != 0) {
        cnt = (({
            let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize))).wrapping_add(
                (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo))) as u32)
                    .wrapping_mul(4),
            );
            m.r_i32(__a)
        } as u32)
            .wrapping_sub(size.wrapping_mul(16u32)) as i32);
        if (cnt < 0i32) {
            cnt = 0i32;
        }
        if !(m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo))) != 0) {
            let _ = {
                let __t6: u32 = (((((m
                    .r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuff))))
                .wrapping_add(
                    (rt::div_s32(
                        m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffSize))),
                        2i32,
                    ) as u32),
                ) as u32)
                    & 0xfffffffu32)
                    | 0x20000000u32) as u32);
                let __t7: u32 = ((m
                    .r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuff))))
                .wrapping_add(m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMANext)))))
                .wrapping_add(size.wrapping_mul(16u32));
                let __t8: u32 = (cnt as u32);
                (m.call(0x125ba0, &[rt::sx(__t6), rt::sx(__t7), rt::sx(__t8)], &[])
                    .0 as u32)
            };
            {
                let __a = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMANext));
                let __v = (rt::div_s32(
                    m.r_i32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffSize))),
                    2i32,
                ) as u32);
                m.w_u32(__a, __v);
            }
        } else {
            let _ = {
                let __t9: u32 = ((((m
                    .r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuff)))
                    as u32)
                    & 0xfffffffu32)
                    | 0x20000000u32) as u32);
                let __t10: u32 = ((m
                    .r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuff))))
                .wrapping_add(m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMANext)))))
                .wrapping_add(size.wrapping_mul(16u32));
                let __t11: u32 = (cnt as u32);
                (m.call(0x125ba0, &[rt::sx(__t9), rt::sx(__t10), rt::sx(__t11)], &[])
                    .0 as u32)
            };
            m.w_u32(
                mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMANext)),
                0u32,
            );
        }
        {
            let __t12 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo));
            {
                let __a = __t12;
                let __v = (((m.r_u8(__t12) as i32) ^ 1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        {
            let __t13 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffFull));
            {
                let __a = __t13;
                let __v = (((m.r_u8(__t13) as i32)
                    & !(1i32.wrapping_shl(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo)))
                            as u32),
                    ))) as u8);
                m.w_u8(__a, __v);
            }
        }
        {
            let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDemuxPermission)))
                .wrapping_add(
                    (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo)))
                        as u32),
                );
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = (mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAReqSize))).wrapping_add(
                (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMASendBufNo))) as u32)
                    .wrapping_mul(4),
            );
            let __v = cnt;
            m.w_i32(__a, __v);
        }
    }
    {
        let _ = m.call(0x118df0, &[], &[]);
    };
}

pub(super) fn run_30f5d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_moviedma4req_30f5d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuff) == 0xf0);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuffFull) == 0x108);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuffSize) == 0xf4);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMAFlag) == 0x104);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMANext) == 0x100);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMAReqSize) == 0xf8);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMASendBufNo) == 0x105);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDemuxPermission) == 0x10a);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrStatus) == 0xa);
};

/// `Cms_MovieGetPicture` at `0x30f9f0` (308 bytes), from `cms_movie/30f9f0_Cms_MovieGetPicture.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_moviegetpicture_30f9f0(g: &mut dyn Guest, mstr: u32, pBuf: u32, mb_cnt: i32) -> i32 {
    let mut m = Mem::new(g);
    cms_moviegetpicture_30f9f0_body(&mut m, mstr, pBuf, mb_cnt)
}

fn cms_moviegetpicture_30f9f0_body(
    m: &mut Mem<'_>,
    mut mstr: u32,
    mut pBuf: u32,
    mut mb_cnt: i32,
) -> i32 {
    let mut ret: i32 = 0i32;
    ret = (-1i32);
    if ({
        let __t1: u32 = mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */);
        (m.call(0x1099a8, &[rt::sx(__t1)], &[]).0 as i32)
    } != 0)
    {
        return ret;
    }
    let _ = {
        let __t2: i32 = m.r_i32(0x52465cu32);
        (m.call(0x10ed20, &[__t2 as i64 as u64], &[]).0 as i32)
    };
    if ((!(((m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) as i32) & 16i32)
        != 0)
        && (m.r_u16(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus))) != 0))
        && (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMAFlag))) != 0))
    {
        ret = 0i32;
        if ({
            let __t3: u32 = mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */);
            let __t4: u32 = pBuf;
            let __t5: i32 = mb_cnt;
            (m.call(
                0x109888,
                &[rt::sx(__t3), rt::sx(__t4), __t5 as i64 as u64],
                &[],
            )
            .0 as i32)
        } < 0i32)
        {
            {
                let __t6: u32 = 0x4a1020u32;
                {
                    let _ = m.call(0x126f60, &[rt::sx(__t6)], &[]);
                }
            };
        } else {
            {
                let _ = m.call(0x118da0, &[], &[]);
            };
            if (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureCnt))) != 0) {
                {
                    let __t7 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureBuffNo));
                    {
                        let __a = __t7;
                        let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __t8 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureBuffNo));
                    {
                        let __a = __t8;
                        let __v = (rt::rem_u32(
                            (m.r_u8(__t8) as u32),
                            (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureCnt)))
                                as u32),
                        ) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            {
                let __t9 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureDecCnt));
                {
                    let __a = __t9;
                    let __v = ((m.r_i8(__t9) as i32).wrapping_add(1i32) as i8);
                    m.w_i8(__a, __v);
                }
            }
            {
                let _ = m.call(0x118df0, &[], &[]);
            };
            if ({
                ret = {
                    let __t10: u32 =
                        mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */);
                    (m.call(0x1099a8, &[rt::sx(__t10)], &[]).0 as i32)
                };
                let __t11: i32 = ret;
                __t11
            } != 0i32)
            {
                {
                    let __t12 = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrStatus));
                    {
                        let __a = __t12;
                        let __v = (((m.r_u16(__t12) as i32) | 16i32) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                ret = 1i32;
            }
        }
    }
    let _ = {
        let __t13: i32 = m.r_i32(0x52465cu32);
        (m.call(0x10ed00, &[__t13 as i64 as u64], &[]).0 as i32)
    };
    return ret;
}

pub(super) fn run_30f9f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cms_moviegetpicture_30f9f0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMAFlag) == 0x104);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureBuffNo) == 0x130);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureCnt) == 0x12e);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureDecCnt) == 0x12f);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrStatus) == 0xa);
};

/// `Cms_MovieSetVolume` at `0x30fb30` (120 bytes), from `cms_movie/30fb30_Cms_MovieSetVolume.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_moviesetvolume_30fb30(g: &mut dyn Guest, p: u32, vol: u16) {
    let mut m = Mem::new(g);
    cms_moviesetvolume_30fb30_body(&mut m, p, vol)
}

fn cms_moviesetvolume_30fb30_body(m: &mut Mem<'_>, mut p: u32, mut vol: u16) {
    let mut buf: u32 = 0u32;
    buf = (m.call(0x27e670, &[], &[]).0 as u32);
    m.w_i32(
        p.wrapping_add(0x144 /* CMS_MOVIE_STREAM::m144 */),
        ((vol as i32) & 0xffffi32),
    );
    {
        let __a = buf /* CMS_EE_SEND_DATA::m0 */;
        let __v = m.r_u8(p.wrapping_add(8 /* CMS_MOVIE_STREAM::m8 */));
        m.w_u8(__a, __v);
    }
    m.w_u8(buf.wrapping_add(1 /* CMS_EE_SEND_DATA::m1 */), 17u8);
    m.w_u16(buf.wrapping_add(2 /* CMS_EE_SEND_DATA::m2 */), vol);
    {
        let __t1: u32 = 0x30000u32;
        let __t2: u32 = buf;
        let __t3: i32 = 16i32;
        let __t4: u32 = 0x0u32;
        let __t5: i32 = 0i32;
        {
            let _ = m.call(
                0x27e560,
                &[
                    rt::sx(__t1),
                    rt::sx(__t2),
                    __t3 as i64 as u64,
                    rt::sx(__t4),
                    __t5 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t6: u32 = buf;
        {
            let _ = m.call(0x27e620, &[rt::sx(__t6)], &[]);
        }
    };
}

pub(super) fn run_30fb30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_moviesetvolume_30fb30_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u16,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `Cms_MovieInit` at `0x30fbb0` (368 bytes), from `cms_movie/30fbb0_Cms_MovieInit.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_movieinit_30fbb0(
    g: &mut dyn Guest,
    mstr: u32,
    audio: u32,
    pWork: u32,
    pDMA: u32,
    pPbuff: u32,
    Psize: u32,
    pBgm: u32,
    Bsize: u32,
    Width: u32,
    Height: u32,
    spu_adrs: u32,
    spu_size: u32,
) {
    let mut m = Mem::new(g);
    cms_movieinit_30fbb0_body(
        &mut m, mstr, audio, pWork, pDMA, pPbuff, Psize, pBgm, Bsize, Width, Height, spu_adrs,
        spu_size,
    )
}

fn cms_movieinit_30fbb0_body(
    m: &mut Mem<'_>,
    mut mstr: u32,
    mut audio: u32,
    mut pWork: u32,
    mut pDMA: u32,
    mut pPbuff: u32,
    mut Psize: u32,
    mut pBgm: u32,
    mut Bsize: u32,
    mut Width: u32,
    mut Height: u32,
    mut spu_adrs: u32,
    mut spu_size: u32,
) {
    let mut pMpeg: u32 = 0u32;
    pMpeg = mstr.wrapping_add(0x88 /* CMS_MOVIE_STREAM::CmsMovieMpeg */);
    m.w_u32(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuff)),
        pDMA,
    );
    {
        let __a = mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieDMABuffSize));
        let __v = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsStrBuffSize)));
        m.w_u32(__a, __v);
    }
    m.w_u32(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureBuff)),
        pPbuff,
    );
    m.w_u32(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureBuffSize)),
        Psize,
    );
    m.w_u8(
        mstr.wrapping_add(0x12e /* CMS_MOVIE_STREAM::CmsMoviePictureBuffNum */),
        (rt::div_u32(Psize, (Width.wrapping_mul(Height)).wrapping_mul(4u32)) as u8),
    );
    m.w_u8(
        mstr.wrapping_add(0x13c /* CMS_MOVIE_STREAM::CmsMovieBgmStatus */),
        0u8,
    );
    m.w_u8(
        mstr.wrapping_add(0x143 /* CMS_MOVIE_STREAM::CmsMovieAudio */),
        (audio as u8),
    );
    m.w_u32(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMBuff)),
        pBgm,
    );
    m.w_u32(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMBuffSize)),
        Bsize,
    );
    m.w_u32(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBgmSPUBuff)),
        spu_adrs,
    );
    m.w_u32(
        mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBgmSPUBuffSize)),
        spu_size,
    );
    m.w_i16(
        mstr.wrapping_add(0xec /* CMS_MOVIE_STREAM::CmsMovieWidth */),
        (Width as i16),
    );
    m.w_i16(
        mstr.wrapping_add(0xee /* CMS_MOVIE_STREAM::CmsMovieHeight */),
        (Height as i16),
    );
    let _ = {
        let __t1: u32 = m.r_u32(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMovieBGMBuff)));
        let __t2: i32 = 0i32;
        let __t3: u32 = Bsize;
        (m.call(
            0x125d58,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t4: u32 = pMpeg;
        let __t5: u32 = pWork;
        let __t6: i32 = ((rt::div_u32((Width.wrapping_mul(Height)).wrapping_mul(9u32), 2u32))
            .wrapping_add(0x2800u32) as i32);
        (m.call(
            0x108be8,
            &[rt::sx(__t4), rt::sx(__t5), __t6 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t7: u32 = pMpeg;
        let __t8: i32 = 0i32;
        let __t9: u32 = 0x30ee90u32;
        let __t10: u32 = mstr;
        (m.call(
            0x109a00,
            &[
                rt::sx(__t7),
                __t8 as i64 as u64,
                rt::sx(__t9),
                rt::sx(__t10),
            ],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t11: u32 = pMpeg;
        let __t12: i32 = 1i32;
        let __t13: u32 = 0x30ede0u32;
        let __t14: u32 = mstr;
        (m.call(
            0x109a00,
            &[
                rt::sx(__t11),
                __t12 as i64 as u64,
                rt::sx(__t13),
                rt::sx(__t14),
            ],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t15: u32 = pMpeg;
        let __t16: i32 = 4i32;
        let __t17: u32 = 0x30edd0u32;
        let __t18: u32 = mstr;
        (m.call(
            0x109a00,
            &[
                rt::sx(__t15),
                __t16 as i64 as u64,
                rt::sx(__t17),
                rt::sx(__t18),
            ],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t19: u32 = pMpeg;
        let __t20: i32 = 0i32;
        let __t21: i32 = 0i32;
        let __t22: u32 = 0x30f540u32;
        let __t23: u32 = mstr;
        (m.call(
            0x10de80,
            &[
                rt::sx(__t19),
                __t20 as i64 as u64,
                __t21 as i64 as u64,
                rt::sx(__t22),
                rt::sx(__t23),
            ],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t24: u32 = pMpeg;
        let __t25: i32 = 2i32;
        let __t26: i32 = 0i32;
        let __t27: u32 = 0x30f420u32;
        let __t28: u32 = mstr;
        (m.call(
            0x10de80,
            &[
                rt::sx(__t24),
                __t25 as i64 as u64,
                __t26 as i64 as u64,
                rt::sx(__t27),
                rt::sx(__t28),
            ],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t29: u32 = pMpeg;
        let __t30: i32 = 3i32;
        let __t31: i32 = 0i32;
        let __t32: u32 = 0x30f120u32;
        let __t33: u32 = mstr;
        (m.call(
            0x10de80,
            &[
                rt::sx(__t29),
                __t30 as i64 as u64,
                __t31 as i64 as u64,
                rt::sx(__t32),
                rt::sx(__t33),
            ],
            &[],
        )
        .0 as u32)
    };
}

pub(super) fn run_30fbb0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_movieinit_30fbb0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
            rt_arg(int, 4) as u32,
            rt_arg(int, 5) as u32,
            rt_arg(int, 6) as u32,
            rt_arg(int, 7) as u32,
            rt_arg(int, 8) as u32,
            rt_arg(int, 9) as u32,
            rt_arg(int, 10) as u32,
            rt_arg(int, 11) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMBuff) == 0x150);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBGMBuffSize) == 0x154);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBgmSPUBuff) == 0x16c);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieBgmSPUBuffSize) == 0x170);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuff) == 0xf0);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMovieDMABuffSize) == 0xf4);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureBuff) == 0x124);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureBuffSize) == 0x128);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsStrBuffSize) == 0x20);
};
