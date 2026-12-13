//! Draft translations of `c_motion_spline` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classMOTION_SPLINE::set` at `0x241b30` (3224 bytes), from `c_motion_spline/241b30_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - calls through a pointer: argument registers the declared type does not use are passed through from this function's own arguments, as the original leaves them
/// - unsigned int to float conversion (sequence unverified)
pub fn set_241b30(g: &mut dyn Guest, this: u32, data: u32, attr: u32) -> u32 {
    let mut m = Mem::new(g);
    set_241b30_body(&mut m, this, data, attr)
}

fn set_241b30_body(m: &mut Mem<'_>, this: u32, mut data: u32, mut attr: u32) -> u32 {
    let fp = m.enter(0x74);
    let mut pSmw: u32 = 0u32;
    let mut pModel: u32 = 0u32;
    let mut pJnt: u32 = 0u32;
    let mut mot_no: u8 = 0u8;
    let mut hokan_frame: u8 = 0u8;
    let mut start_frame: u16 = 0u16;
    let mut end_frame: u16 = 0u16;
    let mut jnt_num_max: u8 = 0u8;
    let mut null_trans_no: i8 = 0i8;
    let mut track_no: u8 = 0u8;
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    let mut k: i32 = 0i32;
    let mut sel_no: i32 = 0i32;
    let mut max_no: i32 = 0i32;
    let mut wkno: u32 = 0u32;
    let mut pDat: u32 = 0u32;
    let mut ptrack: u32 = 0u32;
    let mut move_flag: i32 = 0i32;
    let mut type_: u32 = 0u32;
    pModel = m.r_u32(this.wrapping_add(off!(classMOTION_BASE, mpModel)));
    mot_no = ((data & 255u32) as u8);
    hokan_frame = ((data.wrapping_shr(8u32) & 255u32) as u8);
    start_frame = ((data.wrapping_shr(16u32) & 0xfffu32) as u16);
    track_no = ((data.wrapping_shr(28u32) & 15u32) as u8);
    pSmw = {
        let __t1: u32 = this;
        let __t2: u32 = (attr & 3u32);
        set_241b30__motion_spline_work_get(m, __t1, __t2)
    };
    if !(pSmw != 0) {
        {
            let __r = 0u32;
            m.leave(fp);
            return __r;
        }
    }
    if ((m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id_old))) as i32)
        != (m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id))) as i32))
    {
        {
            let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id_old));
            let __v = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id)));
            m.w_u8(__a, __v);
        }
        {
            let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pLmq));
            let __v = {
                let __t3: u32 = 0x4b1bf8u32;
                let __t4: u8 = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id)));
                (m.call(0x158760, &[rt::sx(__t3), __t4 as u64], &[]).0 as u32)
            };
            m.w_u32(__a, __v);
        }
    }
    if ((m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id2_old))) as i32)
        != (m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id2))) as i32))
    {
        {
            let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id2_old));
            let __v = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id2)));
            m.w_u8(__a, __v);
        }
        {
            let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pLmq2));
            let __v = {
                let __t5: u32 = 0x4b1bf8u32;
                let __t6: u8 = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id2)));
                (m.call(0x158760, &[rt::sx(__t5), __t6 as u64], &[]).0 as u32)
            };
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = (fp + 0x4c);
        let __v = m.r_u32(this.wrapping_add(off!(classMOTION_BASE, mpLmq)));
        m.w_u32(__a, __v);
    }
    {
        let __a = (fp + 0x58);
        let __v = m.r_u8(this.wrapping_add(off!(classMOTION_BASE, mMotion_set_id)));
        m.w_u8(__a, __v);
    }
    {
        let __a = (fp + 0x4c).wrapping_add(4);
        let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pLmq)));
        m.w_u32(__a, __v);
    }
    {
        let __a = (fp + 0x58).wrapping_add(1);
        let __v = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id)));
        m.w_u8(__a, __v);
    }
    {
        let __a = (fp + 0x4c).wrapping_add(8);
        let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pLmq2)));
        m.w_u32(__a, __v);
    }
    {
        let __a = (fp + 0x58).wrapping_add(2);
        let __v = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_set_id2)));
        m.w_u8(__a, __v);
    }
    sel_no = (-1i32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 3i32) {
            break;
        }
        m.w_u32((fp + 0).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
        if ((m.r_u32((fp + 0x4c).wrapping_add((i as u32).wrapping_mul(4))) != 0)
            && ((mot_no as u32) < {
                let __a = m.r_u32((fp + 0x4c).wrapping_add((i as u32).wrapping_mul(4)));
                m.r_u32(__a)
            }))
        {
            if ({
                {
                    let __a = (fp + 0x3c).wrapping_add((i as u32).wrapping_mul(4));
                    let __v = {
                        let __a = (m.r_u32((fp + 0x4c).wrapping_add((i as u32).wrapping_mul(4))))
                            .wrapping_add(
                                ((mot_no as i32).wrapping_add(1i32) as u32).wrapping_mul(4),
                            );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                let __t7: u32 = m.r_u32((fp + 0x3c).wrapping_add((i as u32).wrapping_mul(4)));
                __t7
            } != 0)
            {
                sel_no = i;
                {
                    let __a = (fp + 0).wrapping_add((i as u32).wrapping_mul(4));
                    let __v = (m.r_u32((fp + 0x4c).wrapping_add((i as u32).wrapping_mul(4))))
                        .wrapping_add(
                            m.r_u32((fp + 0x3c).wrapping_add((i as u32).wrapping_mul(4))),
                        );
                    m.w_u32(__a, __v);
                }
            }
        }
        i = i.wrapping_add(1i32);
    }
    if (sel_no < 0i32) {
        m.w_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion)), 0x0u32);
        {
            let __r = 0u32;
            m.leave(fp);
            return __r;
        }
    }
    if (((((attr & 16u32) != 0)
        && ((m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_no))) as i32)
            == (mot_no as i32)))
        && ((m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion))) as u32)
            == (m.r_u32((fp + 0).wrapping_add((sel_no as u32).wrapping_mul(4))) as u32)))
        && ((attr & 128u32)
            == (m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Attr))) & 128u32)))
    {
        {
            let __r = 0u32;
            m.leave(fp);
            return __r;
        }
    }
    max_no = 0i32;
    jnt_num_max = 0u8;
    end_frame = (({
        let __a = m.r_u32((fp + 0).wrapping_add((sel_no as u32).wrapping_mul(4)));
        m.r_u16(__a)
    } as i32)
        .wrapping_sub(1i32) as u16);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 3i32) {
            break;
        }
        if (m.r_u32((fp + 0).wrapping_add((i as u32).wrapping_mul(4))) != 0) {
            {
                let __a = (fp + 0x48).wrapping_add((i as u32));
                let __v = {
                    let __a = (m.r_u32((fp + 0).wrapping_add((i as u32).wrapping_mul(4))))
                        .wrapping_add(2);
                    m.r_u8(__a)
                };
                m.w_u8(__a, __v);
            }
            {
                let __a = (fp + 0xc).wrapping_add((i as u32).wrapping_mul(4));
                let __v =
                    (m.r_u32((fp + 0).wrapping_add((i as u32).wrapping_mul(4)))).wrapping_add(3);
                m.w_u32(__a, __v);
            }
            {
                let __a = (fp + 0x18).wrapping_add((i as u32).wrapping_mul(4));
                let __v = (m.r_u32((fp + 0xc).wrapping_add((i as u32).wrapping_mul(4))))
                    .wrapping_add((m.r_u8((fp + 0x48).wrapping_add((i as u32))) as u32));
                m.w_u32(__a, __v);
            }
            {
                let __a = (fp + 0x24).wrapping_add((i as u32).wrapping_mul(4));
                let __v = ((((m.r_u8((fp + 0x48).wrapping_add((i as u32))) as u32).wrapping_add(
                    (m.r_u32((fp + 0x18).wrapping_add((i as u32).wrapping_mul(4))) as u32),
                ))
                .wrapping_add(3u32)
                    & 0xfffffffcu32) as u32);
                m.w_u32(__a, __v);
            }
            {
                let __a = (fp + 0x30).wrapping_add((i as u32).wrapping_mul(4));
                let __v = (m.r_u32((fp + 0).wrapping_add((i as u32).wrapping_mul(4))))
                    .wrapping_add({
                        let __a = m.r_u32((fp + 0x24).wrapping_add((i as u32).wrapping_mul(4)));
                        m.r_u32(__a)
                    });
                m.w_u32(__a, __v);
            }
            pDat = ((m.r_u32((fp + 0x30).wrapping_add((i as u32).wrapping_mul(4))))
                .wrapping_add((end_frame as u32).wrapping_mul(4)))
            .wrapping_add(4);
            m.w_u32((fp + 0x5c).wrapping_add((i as u32).wrapping_mul(4)), pDat);
            if ({
                let __a = (m.r_u32((fp + 0x5c).wrapping_add((i as u32).wrapping_mul(4))))
                    .wrapping_add(off!(MOTION_SE_SEQUENCE_TBL, magic));
                m.r_u32(__a)
            } == 0x44534553u32)
            {
                pDat = pDat.wrapping_add(
                    ((({
                        let __a = (m.r_u32((fp + 0x5c).wrapping_add((i as u32).wrapping_mul(4))))
                            .wrapping_add(off!(MOTION_SE_SEQUENCE_TBL, tbl_num));
                        m.r_u16(__a)
                    } as i32)
                        .wrapping_sub(1i32) as u32)
                        .wrapping_mul(0x20u32))
                    .wrapping_add(0x28u32),
                );
            } else {
                m.w_u32((fp + 0x5c).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            }
            m.w_u32((fp + 0x68).wrapping_add((i as u32).wrapping_mul(4)), pDat);
            if ({
                let __a = (m.r_u32((fp + 0x68).wrapping_add((i as u32).wrapping_mul(4))))
                    .wrapping_add(off!(MOTION_TRACK_TBL, magic));
                m.r_u32(__a)
            } == 0x4b435254u32)
            {
                pDat = pDat.wrapping_add(
                    ((({
                        let __a = (m.r_u32((fp + 0x68).wrapping_add((i as u32).wrapping_mul(4))))
                            .wrapping_add(off!(MOTION_TRACK_TBL, track_num));
                        m.r_u16(__a)
                    } as i32)
                        .wrapping_sub(1i32) as u32)
                        .wrapping_mul(4u32))
                    .wrapping_add(0xcu32),
                );
            } else {
                m.w_u32((fp + 0x68).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            }
            {
                let __t8 = (fp + 0x24).wrapping_add((i as u32).wrapping_mul(4));
                {
                    let __a = __t8;
                    let __v = (m.r_u32(__t8)).wrapping_add(4);
                    m.w_u32(__a, __v);
                }
            }
            if ((m.r_u8((fp + 0x48).wrapping_add((i as u32))) as i32) >= (jnt_num_max as i32)) {
                jnt_num_max = m.r_u8((fp + 0x48).wrapping_add((i as u32)));
                max_no = i;
            }
        } else {
            m.w_u8((fp + 0x48).wrapping_add((i as u32)), 0u8);
            m.w_u32((fp + 0xc).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            m.w_u32((fp + 0x18).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            m.w_u32((fp + 0x24).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            m.w_u32((fp + 0x30).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            m.w_u32((fp + 0x68).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            m.w_u32((fp + 0x5c).wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
        }
        i = i.wrapping_add(1i32);
    }
    m.w_u8(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Play_motion_set)),
        0u8,
    );
    null_trans_no = (-1i8);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < (jnt_num_max as i32)) {
            break;
        }
        m.w_u32(
            (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSlope)))
                .wrapping_add((i as u32).wrapping_mul(4)),
            0x0u32,
        );
        j = 2i32;
        'l1: loop {
            m.step();
            if !(j >= 0i32) {
                break;
            }
            if (m.r_u32((fp + 0).wrapping_add((j as u32).wrapping_mul(4))) != 0) {
                {
                    let __t9 = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Play_motion_set));
                    {
                        let __a = __t9;
                        let __v = (((m.r_u8(__t9) as i32) | 1i32.wrapping_shl((j as u32))) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                if (j != max_no) {
                    k = 0i32;
                    'l2: loop {
                        m.step();
                        if !(k < (m.r_u8((fp + 0x48).wrapping_add((j as u32))) as i32)) {
                            break;
                        }
                        if ((({
                            let __a = (m
                                .r_u32((fp + 0xc).wrapping_add((max_no as u32).wrapping_mul(4))))
                            .wrapping_add((i as u32));
                            m.r_u8(__a)
                        } as i32)
                            == ({
                                let __a = (m
                                    .r_u32((fp + 0xc).wrapping_add((j as u32).wrapping_mul(4))))
                                .wrapping_add((k as u32));
                                m.r_u8(__a)
                            } as i32))
                            && (({
                                let __a = (m.r_u32(
                                    (fp + 0x18).wrapping_add((max_no as u32).wrapping_mul(4)),
                                ))
                                .wrapping_add((i as u32));
                                m.r_u8(__a)
                            } as i32)
                                == ({
                                    let __a = (m.r_u32(
                                        (fp + 0x18).wrapping_add((j as u32).wrapping_mul(4)),
                                    ))
                                    .wrapping_add((k as u32));
                                    m.r_u8(__a)
                                } as i32)))
                        {
                            {
                                let __a = (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSlope)))
                                    .wrapping_add((i as u32).wrapping_mul(4));
                                let __v = (m
                                    .r_u32((fp + 0).wrapping_add((j as u32).wrapping_mul(4))))
                                .wrapping_add({
                                    let __a = (m.r_u32(
                                        (fp + 0x24).wrapping_add((j as u32).wrapping_mul(4)),
                                    ))
                                    .wrapping_add((k as u32).wrapping_mul(4));
                                    m.r_u32(__a)
                                });
                                m.w_u32(__a, __v);
                            }
                            break 'l2;
                        }
                        k = k.wrapping_add(1i32);
                    }
                    if (m.r_u32(
                        (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSlope)))
                            .wrapping_add((i as u32).wrapping_mul(4)),
                    ) != 0)
                    {
                        break 'l1;
                    }
                } else {
                    {
                        let __a = (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSlope)))
                            .wrapping_add((i as u32).wrapping_mul(4));
                        let __v = (m.r_u32((fp + 0).wrapping_add((max_no as u32).wrapping_mul(4))))
                            .wrapping_add({
                                let __a = (m.r_u32(
                                    (fp + 0x24).wrapping_add((max_no as u32).wrapping_mul(4)),
                                ))
                                .wrapping_add((i as u32).wrapping_mul(4));
                                m.r_u32(__a)
                            });
                        m.w_u32(__a, __v);
                    }
                    break 'l1;
                }
            }
            j = j.wrapping_sub(1i32);
        }
        m.w_u16(
            ((pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Spline_no)))
                .wrapping_add((i as u32).wrapping_mul(6)))
            .wrapping_add(4),
            0u16,
        );
        m.w_u16(
            ((pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Spline_no)))
                .wrapping_add((i as u32).wrapping_mul(6)))
            .wrapping_add(2),
            0u16,
        );
        m.w_u16(
            (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Spline_no)))
                .wrapping_add((i as u32).wrapping_mul(6)),
            0u16,
        );
        if (((({
            let __a = (m.r_u32((fp + 0xc).wrapping_add((max_no as u32).wrapping_mul(4))))
                .wrapping_add((i as u32));
            m.r_u8(__a)
        } as i32)
            & 1i32)
            != 0)
            && ((({
                let __a = (m.r_u32((fp + 0xc).wrapping_add((max_no as u32).wrapping_mul(4))))
                    .wrapping_add((i as u32));
                m.r_u8(__a)
            } as i32)
                & 4i32)
                != 0))
        {
            null_trans_no = (i as i8);
        }
        i = i.wrapping_add(1i32);
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < (m.r_u16(pModel.wrapping_add(0x6a /* classMODEL::mParts_num */)) as i32)) {
            break;
        }
        pJnt = (m.r_u32(pModel.wrapping_add(0x80 /* classMODEL::mpParts */)))
            .wrapping_add((i as u32).wrapping_mul(0xe0));
        {
            let __t10 = pJnt.wrapping_add(0xd6 /* _JNT_WK::mFlag */);
            {
                let __a = __t10;
                let __v = (((m.r_u16(__t10) as i32) & 0xfff7i32) as u16);
                m.w_u16(__a, __v);
            }
        }
        i = i.wrapping_add(1i32);
    }
    if ((m.r_u32(this.wrapping_add(off!(classMOTION_BASE, mCommon_attr))) & 1u32) != 0) {
        hokan_frame = 0u8;
        {
            let __t11 = this.wrapping_add(off!(classMOTION_BASE, mCommon_attr));
            {
                let __a = __t11;
                let __v = (m.r_u32(__t11) & 0xfffffffeu32);
                m.w_u32(__a, __v);
            }
        }
    }
    if !((attr & 32u32) != 0) {
        if ((hokan_frame != 0) && !((attr & 2u32) != 0)) {
            m.w_f32(
                pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Hokan_frame_max)),
                Ps2F32::from_i32(hokan_frame as i32),
            );
            m.w_f32(
                pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Hokan_frame)),
                Ps2F32::from_i32((hokan_frame as i32).wrapping_sub(1i32) as i32),
            );
            if ((attr & 0x100u32) != 0) {
                {
                    let __t12: u32 = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_hokan));
                    let __t13: u32 = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_sub));
                    set_241b30__scevu0copyvector(m, __t12, __t13)
                };
            }
            i = 0i32;
            'l0: loop {
                m.step();
                if !(i < (m.r_u16(pModel.wrapping_add(0x6a /* classMODEL::mParts_num */)) as i32)) {
                    break;
                }
                'c0: {
                    pJnt = (m.r_u32(pModel.wrapping_add(0x80 /* classMODEL::mpParts */)))
                        .wrapping_add((i as u32).wrapping_mul(0xe0));
                    if ((attr & 5u32) != 0) {
                        if ((attr & 4u32) != 0) {
                            if !(((m.r_u16(pJnt.wrapping_add(0xd6 /* _JNT_WK::mFlag */)) as i32)
                                & 4i32)
                                != 0)
                            {
                                break 'c0;
                            }
                        } else {
                            if !(((m.r_u16(pJnt.wrapping_add(0xd6 /* _JNT_WK::mFlag */)) as i32)
                                & 2i32)
                                != 0)
                            {
                                break 'c0;
                            }
                        }
                    }
                    {
                        let __t14: u32 = pJnt.wrapping_add(0x80 /* _JNT_WK::mLmat */);
                        let __t15: u32 = pJnt /* _JNT_WK::mMat */;
                        set_241b30__vu0copymatrixmovew(m, __t14, __t15)
                    };
                }
                i = i.wrapping_add(1i32);
            }
            if (m.r_u32(this.wrapping_add(off!(classMOTION_BASE, mpWep_model))) != 0) {
                i = 0i32;
                'l0: loop {
                    m.step();
                    if !(i
                        < ({
                            let __a = (m
                                .r_u32(this.wrapping_add(off!(classMOTION_BASE, mpWep_model))))
                            .wrapping_add(0x6a /* classMODEL::mParts_num */);
                            m.r_u16(__a)
                        } as i32))
                    {
                        break;
                    }
                    'c0: {
                        pJnt = ({
                            let __a = (m
                                .r_u32(this.wrapping_add(off!(classMOTION_BASE, mpWep_model))))
                            .wrapping_add(0x80 /* classMODEL::mpParts */);
                            m.r_u32(__a)
                        })
                        .wrapping_add((i as u32).wrapping_mul(0xe0));
                        if ((attr & 5u32) != 0) {
                            if ((attr & 4u32) != 0) {
                                if !(((m.r_u16(pJnt.wrapping_add(0xd6 /* _JNT_WK::mFlag */))
                                    as i32)
                                    & 4i32)
                                    != 0)
                                {
                                    break 'c0;
                                }
                            } else {
                                if !(((m.r_u16(pJnt.wrapping_add(0xd6 /* _JNT_WK::mFlag */))
                                    as i32)
                                    & 2i32)
                                    != 0)
                                {
                                    break 'c0;
                                }
                            }
                        }
                        {
                            let __t16: u32 = pJnt.wrapping_add(0x80 /* _JNT_WK::mLmat */);
                            let __t17: u32 = pJnt /* _JNT_WK::mMat */;
                            set_241b30__vu0copymatrixmovew(m, __t16, __t17)
                        };
                    }
                    i = i.wrapping_add(1i32);
                }
            }
        } else {
            m.w_f32(
                pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Hokan_frame_max)),
                Ps2F32::from_bits(0x00000000), /* 0.0 */
            );
            m.w_f32(
                pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Hokan_frame)),
                Ps2F32::from_bits(0x00000000), /* 0.0 */
            );
        }
    }
    {
        let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion_track_tbl));
        let __v = m.r_u32((fp + 0x68).wrapping_add((sel_no as u32).wrapping_mul(4)));
        m.w_u32(__a, __v);
    }
    m.w_u8(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Track_no)),
        track_no,
    );
    if (m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion_track_tbl))) != 0) {
        if ((track_no as i32)
            >= ({
                let __a = (m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion_track_tbl))))
                    .wrapping_add(off!(MOTION_TRACK_TBL, track_num));
                m.r_u16(__a)
            } as i32))
        {
            track_no = 0u8;
            {
                let __t18: u32 = 0x49f9e0u32;
                {
                    let _ = m.call(0x126f60, &[rt::sx(__t18)], &[]);
                }
            };
        }
        ptrack = ((m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion_track_tbl))))
            .wrapping_add(off!(MOTION_TRACK_TBL, track)))
        .wrapping_add((track_no as u32).wrapping_mul(4));
        end_frame = (((m.r_u16(ptrack.wrapping_add(off!(MOTION_TRACK, start))) as i32)
            .wrapping_add((m.r_u16(ptrack.wrapping_add(off!(MOTION_TRACK, length))) as i32)))
        .wrapping_sub(1i32) as u16);
        {
            let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_start));
            let __v = ((m.r_u16(ptrack.wrapping_add(off!(MOTION_TRACK, start))) as i32)
                .wrapping_shl(8u32) as u32);
            m.w_u32(__a, __v);
        }
        if ((start_frame as i32) == 0xfffi32) {
            start_frame = end_frame;
        } else {
            start_frame = ((start_frame as i32)
                .wrapping_add((m.r_u16(ptrack.wrapping_add(off!(MOTION_TRACK, start))) as i32))
                as u16);
        }
    } else {
        m.w_u32(
            pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_start)),
            0u32,
        );
        if ((start_frame as i32) == 0xfffi32) {
            start_frame = end_frame;
        }
    }
    m.w_u32(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Attr)),
        (attr | 8u32),
    );
    {
        let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion));
        let __v = m.r_u32((fp + 0).wrapping_add((sel_no as u32).wrapping_mul(4)));
        m.w_u32(__a, __v);
    }
    {
        let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pJnt_kind));
        let __v = m.r_u32((fp + 0xc).wrapping_add((max_no as u32).wrapping_mul(4)));
        m.w_u32(__a, __v);
    }
    {
        let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pJnt_no));
        let __v = m.r_u32((fp + 0x18).wrapping_add((max_no as u32).wrapping_mul(4)));
        m.w_u32(__a, __v);
    }
    {
        let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pMotion_se_tbl));
        let __v = m.r_u32((fp + 0x5c).wrapping_add((sel_no as u32).wrapping_mul(4)));
        m.w_u32(__a, __v);
    }
    {
        let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSequence));
        let __v = m.r_u32((fp + 0x30));
        m.w_u32(__a, __v);
    }
    {
        let __a = (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSequence))).wrapping_add(4);
        let __v = m.r_u32((fp + 0x30).wrapping_add(4));
        m.w_u32(__a, __v);
    }
    {
        let __a = (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSequence))).wrapping_add(8);
        let __v = m.r_u32((fp + 0x30).wrapping_add(8));
        m.w_u32(__a, __v);
    }
    m.w_i8(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Null_trans_no)),
        null_trans_no,
    );
    m.w_u8(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_no)),
        mot_no,
    );
    m.w_u8(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Joint_num)),
        jnt_num_max,
    );
    m.w_u32(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no)),
        ((start_frame as i32).wrapping_shl(8u32) as u32),
    );
    m.w_u32(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_max)),
        ((end_frame as i32).wrapping_shl(8u32) as u32),
    );
    if (m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no)))
        > m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_max))))
    {
        {
            let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_max)));
            m.w_u32(__a, __v);
        }
    }
    m.w_i32(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_add)),
        0x100i32,
    );
    m.w_f32(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_max_f)),
        Ps2F32::from_i32(end_frame as i32),
    );
    m.w_u32(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_seq)),
        (start_frame as u32),
    );
    {
        let __a = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Sequence));
        let __v = {
            let __t19: u32 = this;
            let __t20: u32 = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_seq)));
            let __t21: u32 = m.r_u32((fp + 0x30));
            let __t22: u32 = m.r_u32((fp + 0x30).wrapping_add(4));
            let __t23: u32 = m.r_u32((fp + 0x30).wrapping_add(8));
            let __t24: u8 = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Play_motion_set)));
            (m.call(
                0x240460,
                &[
                    rt::sx(__t19),
                    rt::sx(__t20),
                    rt::sx(__t21),
                    rt::sx(__t22),
                    rt::sx(__t23),
                    __t24 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    m.w_u32(
        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Sequence_old)),
        0u32,
    );
    if !((attr & 0x4000u32) != 0) {
        m.w_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Result)), 0u32);
    }
    if ((attr & 0x10000u32) != 0) {
        {
            let __t25 = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Attr));
            {
                let __a = __t25;
                let __v = (m.r_u32(__t25) | 0x20000u32);
                m.w_u32(__a, __v);
            }
        }
    }
    if ((null_trans_no as i32) >= 0i32) {
        {
            let __t26: u32 = this;
            let __t27: u32 = pSmw;
            let __t28: u32 = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_max)));
            set_241b30__motion_spline_hermite_frame_set(m, __t26, __t27, __t28)
        };
        {
            let __t29: u32 = this;
            let __t30: u32 = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_last));
            let __t31: u32 = (null_trans_no as u32);
            let __t32: u32 = 0u32;
            {
                let _ = m.call(
                    0x240080,
                    &[rt::sx(__t29), rt::sx(__t30), rt::sx(__t31), rt::sx(__t32)],
                    &[],
                );
            }
        };
        if ((attr & 0x800u32) != 0) {
            move_flag = 0i32;
        } else {
            if ((attr & 0x1000u32) != 0) {
                move_flag = 1i32;
            } else {
                if (!(start_frame != 0) || ((attr & 0x2000u32) != 0)) {
                    move_flag = 2i32;
                } else {
                    move_flag = 0i32;
                }
            }
        }
        's0: {
            match move_flag {
                0i32 => {
                    {
                        let __t33: u32 = this;
                        let __t34: u32 = pSmw;
                        let __t35: u32 =
                            m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no)));
                        set_241b30__motion_spline_hermite_frame_set(m, __t33, __t34, __t35)
                    };
                    {
                        let __t36: u32 = this;
                        let __t37: u32 = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_value));
                        let __t38: u32 = (null_trans_no as u32);
                        let __t39: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x240080,
                                &[rt::sx(__t36), rt::sx(__t37), rt::sx(__t38), rt::sx(__t39)],
                                &[],
                            );
                        }
                    };
                }
                1i32 => {
                    if (m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no)))
                        < (m.r_i32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_add))) as u32))
                    {
                        wkno = ((m
                            .r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_max))))
                        .wrapping_add(0x100u32))
                        .wrapping_sub(
                            (m.r_i32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_add)))
                                as u32),
                        );
                        m.w_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Result)), 4u32);
                    } else {
                        wkno = (m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no))))
                            .wrapping_sub(
                                (m.r_i32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_add)))
                                    as u32),
                            );
                    }
                    {
                        let __t40: u32 = this;
                        let __t41: u32 = pSmw;
                        let __t42: u32 = wkno;
                        set_241b30__motion_spline_hermite_frame_set(m, __t40, __t41, __t42)
                    };
                    {
                        let __t43: u32 = this;
                        let __t44: u32 = pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_value));
                        let __t45: u32 = (null_trans_no as u32);
                        let __t46: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x240080,
                                &[rt::sx(__t43), rt::sx(__t44), rt::sx(__t45), rt::sx(__t46)],
                                &[],
                            );
                        }
                    };
                }
                2i32 => {
                    m.w_f32(
                        pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_value)),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                    m.w_f32(
                        (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_value))).wrapping_add(4),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                    m.w_f32(
                        (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_value))).wrapping_add(8),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                    m.w_f32(
                        (pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Move_value))).wrapping_add(0xc),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                }
                _ => {}
            }
        }
    }
    if (m.r_u32(this.wrapping_add(off!(classMOTION_BASE, mpMotion_set_own))) != 0) {
        {
            let __t49: u32 = m.r_u32(this.wrapping_add(off!(classMOTION_BASE, mpMotion_set_own)));
            let __t47: u32 = {
                let __a = 0x4b0d70u32.wrapping_add(
                    ((m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Attr))) & 2u32)
                        .wrapping_shr(1u32))
                    .wrapping_mul(4),
                );
                m.r_u32(__a)
            };
            let __t48: u32 =
                m.r_u32(this.wrapping_add(off!(classMOTION_BASE, mpMotion_set_own_data)));
            {
                let _ = m.call_through(__t49, &[rt::sx(__t47), rt::sx(__t48)], &[]);
            }
        };
    }
    type_ = 0u32;
    if ((pSmw as u32)
        == ({
            let __t50: u32 = this;
            let __t51: u32 = type_;
            set_241b30__motion_spline_work_get(m, __t50, __t51)
        } as u32))
    {
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mResult));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Result)));
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mMotion_no_old));
            let __v = m.r_u8(this.wrapping_add(off!(classMOTION_BASE, mMotion_no)));
            m.w_u8(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mMotion_no));
            let __v = m.r_u8(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Motion_no)));
            m.w_u8(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mFrame_no));
            let __v =
                (m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no)))).wrapping_shr(8u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mFrame_no_max));
            let __v = ((m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Frame_no_max))))
                .wrapping_shr(8u32) as u16);
            m.w_u16(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mSequence));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Sequence)));
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mSequence_old));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Sequence_old)));
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mpSeq));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, pSequence)));
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mHokan_frame));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Hokan_frame)));
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mHokan_frame_max));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Hokan_frame_max)));
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(off!(classMOTION_BASE, mAttribute));
            let __v = m.r_u32(pSmw.wrapping_add(off!(SPLINE_MOTION_WORK, Attr)));
            m.w_u32(__a, __v);
        }
    }
    {
        let __t52 = this.wrapping_add(off!(classMOTION_BASE, mCommon_attr));
        {
            let __a = __t52;
            let __v = (m.r_u32(__t52) & 0xfffffff7u32);
            m.w_u32(__a, __v);
        }
    }
    if (m.r_i8(0x4ea10bu32) != 0) {
        {
            let __t53 = this.wrapping_add(off!(classMOTION_BASE, mCommon_attr));
            {
                let __a = __t53;
                let __v = (m.r_u32(__t53) | 8u32);
                m.w_u32(__a, __v);
            }
        }
    }
    {
        let __r = 1u32;
        m.leave(fp);
        return __r;
    }
}

fn set_241b30__motion_spline_work_get(m: &mut Mem<'_>, this: u32, mut type_: u32) -> u32 {
    let mut idx: i32 = 0i32;
    let mut p: u32 = 0u32;
    idx = (m.r_i8(
        (this.wrapping_add(0x1f8 /* classMOTION_SPLINE::mMotion_work_no_tbl */))
            .wrapping_add(type_),
    ) as i32);
    if (idx < 0i32) {
        p = 0x0u32;
    } else {
        p = (m.r_u32(this.wrapping_add(off!(classMOTION_SPLINE, mpSpline_motion_work))))
            .wrapping_add((idx as u32).wrapping_mul(0x330));
    }
    return p;
}

fn set_241b30__motion_spline_hermite_frame_set(
    m: &mut Mem<'_>,
    this: u32,
    mut pSmw: u32,
    mut frame: u32,
) {
    m.w_u32(
        this.wrapping_add(off!(classMOTION_SPLINE, mpCurrent_work)),
        pSmw,
    );
    m.w_u32(
        this.wrapping_add(off!(classMOTION_SPLINE, mHermite_frame_no)),
        frame,
    );
    m.w_f32(
        this.wrapping_add(off!(classMOTION_SPLINE, mHermite_frame_no_f)),
        (rt::f32_from_u32(frame) / Ps2F32::from_bits(0x43800000)/* 256.0 */),
    );
}

fn set_241b30__scevu0copyvector(m: &mut Mem<'_>, mut v0: u32, mut v1: u32) {
    let mut t: i128 = 0i128;
    {
        let mut r__t1: u128 = 0u128;
        let mut r__t2: u128 = rt::sx((v0) as u32) as u128;
        let mut r__t3: u128 = rt::sx((v1) as u32) as u128;
        // lq %0,0(%2)
        r__t1 = m.r_u128((r__t3 as u32));
        // sq %0,0(%1)
        m.w_u128((r__t2 as u32), r__t1);
        t = (r__t1 as i128);
    }
}

fn set_241b30__vu0copymatrixmovew(m: &mut Mem<'_>, mut m0: u32, mut m1: u32) {
    let mut t: i32 = 0i32;
    {
        let mut r__t1: u128 = rt::sx((m0) as u32) as u128;
        let mut r__t2: u128 = rt::sx((m1) as u32) as u128;
        let mut r__t3: u128 = (t) as i64 as u64 as u128;
        // lq %2,0(%1)
        r__t3 = m.r_u128((r__t2 as u32));
        // sq %2,0(%0)
        m.w_u128((r__t1 as u32), r__t3);
        // lq %2,16(%1)
        r__t3 = m.r_u128((r__t2 as u32).wrapping_add(16u32));
        // sq %2,16(%0)
        m.w_u128((r__t1 as u32).wrapping_add(16u32), r__t3);
        // lq %2,32(%1)
        r__t3 = m.r_u128((r__t2 as u32).wrapping_add(32u32));
        // sq %2,32(%0)
        m.w_u128((r__t1 as u32).wrapping_add(32u32), r__t3);
        // lq %2,48(%1)
        r__t3 = m.r_u128((r__t2 as u32).wrapping_add(48u32));
        // sq %2,48(%0)
        m.w_u128((r__t1 as u32).wrapping_add(48u32), r__t3);
    }
}

pub(super) fn run_241b30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(set_241b30_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MOTION_SE_SEQUENCE_TBL, magic) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MOTION_SE_SEQUENCE_TBL, tbl_num) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MOTION_TRACK, length) == 0x2);
    assert!(core::mem::offset_of!(sor_types::MOTION_TRACK, start) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MOTION_TRACK_TBL, magic) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MOTION_TRACK_TBL, track) == 0x8);
    assert!(core::mem::offset_of!(sor_types::MOTION_TRACK_TBL, track_num) == 0x4);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Attr) == 0x2dc);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Frame_add) == 0x2f8);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Frame_no) == 0x2f0);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Frame_no_max) == 0x2f4);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Frame_no_max_f) == 0x2fc);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Frame_no_seq) == 0x300);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Frame_no_start) == 0x320);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Hokan_frame) == 0x308);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Hokan_frame_max) == 0x304);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Joint_num) == 0x2e6);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Motion_no) == 0x2e5);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Motion_set_id) == 0x31c);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Motion_set_id2) == 0x31e);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Motion_set_id2_old) == 0x31f);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Motion_set_id_old) == 0x31d);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Move_hokan) == 0x30);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Move_last) == 0x0);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Move_sub) == 0x20);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Move_value) == 0x10);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Null_trans_no) == 0x2e4);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Play_motion_set) == 0x2e7);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Result) == 0x2e0);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Sequence) == 0x30c);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Sequence_old) == 0x310);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Spline_no) == 0x140);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, Track_no) == 0x2e8);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pJnt_kind) == 0x2c8);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pJnt_no) == 0x2cc);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pLmq) == 0x314);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pLmq2) == 0x318);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pMotion) == 0x2c4);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pMotion_se_tbl) == 0x324);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pMotion_track_tbl) == 0x328);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pSequence) == 0x2d0);
    assert!(core::mem::offset_of!(sor_types::SPLINE_MOTION_WORK, pSlope) == 0x40);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mAttribute) == 0x98);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mCommon_attr) == 0x34);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mFrame_no) == 0xac);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mFrame_no_max) == 0xb0);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mHokan_frame) == 0x94);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mHokan_frame_max) == 0x90);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mMotion_no) == 0xb2);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mMotion_no_old) == 0xb3);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mMotion_set_id) == 0x3c);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mResult) == 0xa8);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mSequence) == 0x9c);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mSequence_old) == 0xa0);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mpLmq) == 0x38);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mpModel) == 0x50);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mpMotion_set_own) == 0x60);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mpMotion_set_own_data) == 0x6c);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mpSeq) == 0x8c);
    assert!(core::mem::offset_of!(sor_types::classMOTION_BASE, mpWep_model) == 0x54);
    assert!(core::mem::offset_of!(sor_types::classMOTION_SPLINE, mHermite_frame_no) == 0x1dc);
    assert!(core::mem::offset_of!(sor_types::classMOTION_SPLINE, mHermite_frame_no_f) == 0x1e0);
    assert!(core::mem::offset_of!(sor_types::classMOTION_SPLINE, mpCurrent_work) == 0x1d8);
    assert!(core::mem::offset_of!(sor_types::classMOTION_SPLINE, mpSpline_motion_work) == 0x1d0);
};
