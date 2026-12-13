//! Draft translations of `omc5` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `omc5_init` at `0x3f4040` (540 bytes), from `omc5/3f4040_omc5_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn omc5_init_3f4040(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    omc5_init_3f4040_body(&mut m, pOm)
}

fn omc5_init_3f4040_body(m: &mut Mem<'_>, mut pOm: u32) {
    let mut pOf: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    let mut pJnt: u32 = 0u32;
    let mut size: i32 = 0i32;
    pOf = pOm.wrapping_add(off!(classOM, mOm_free));
    pJnt = ({
        let __a = (pOm.wrapping_add(0x50 /* classOM::mModel */))
            .wrapping_add(0x80 /* classMODEL::mpJnt */);
        m.r_u32(__a)
    })
    .wrapping_add(0xe0);
    {
        let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x270 /* classOM::mTimer0 */);
        let __v = 0i16;
        m.w_i16(__a, __v);
    }
    size = ({
        let __a = (pOm.wrapping_add(0x50 /* classOM::mModel */))
            .wrapping_add(0x6a /* classMODEL::mJnt_num */);
        m.r_u16(__a)
    } as i32)
        .wrapping_shl(7u32);
    {
        let __a = pOf /* OMC5_FREE::mpWork */;
        let __v = {
            let __t1: u32 = 0x4bd6c0u32;
            let __t2: u32 = (size as u32);
            let __t3: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(pOf /* OMC5_FREE::mpWork */) as u32) == 0u32) {
        {
            let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
            let __v = 2u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        return;
    }
    {
        let __a = pOf.wrapping_add(4 /* OMC5_FREE::mpAa */);
        let __v = {
            let __t4: u32 = 0x4e8080u32;
            let __t5: u8 = 1u8;
            let __t6: u8 = 4u8;
            let __t7: u32 = pOm;
            let __t8: u32 = 0x494060u32;
            let __t9: u32 = 0x494070u32;
            let __t10: i16 = 0i16;
            let __t11: i16 = 0i16;
            let __t12: i16 = 0x800i16;
            let __t13: u16 = 17u16;
            (m.call(
                0x1d7e40,
                &[
                    rt::sx(__t4),
                    __t5 as u64,
                    __t6 as u64,
                    rt::sx(__t7),
                    rt::sx(__t8),
                    rt::sx(__t9),
                    __t10 as i64 as u64,
                    __t11 as i64 as u64,
                    __t12 as i64 as u64,
                    __t13 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(pOf.wrapping_add(4 /* OMC5_FREE::mpAa */)))
            .wrapping_add(off!(ACT_ATR_PARAM, Act_kind));
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    if ((m.r_u32(pOf.wrapping_add(4 /* OMC5_FREE::mpAa */)) as u32) == 0u32) {
        let _ = {
            let __t14: u32 = 0x4af290u32;
            (m.call(0x126f60, &[rt::sx(__t14)], &[]).0 as i32)
        };
    }
    {
        let __t15: u32 = pOm;
        omc5_init_3f4040__omc5_adj_add(m, __t15)
    };
    {
        let __a = pOm.wrapping_add(0x304 /* classOM::mWeight */);
        let __v = 100i16;
        m.w_i16(__a, __v);
    }
    if ({
        let __t16: u32 = (({
            let __a = pOm.wrapping_add(0x18 /* classOM::mFree0 */);
            m.r_u8(__a)
        } as i32)
            .wrapping_add(144i32) as u32);
        omc5_init_3f4040__omc5_flag_check(m, __t16)
    } != 0)
    {
        {
            let __a = pJnt.wrapping_add(0x34 /* _JNT_WK::mPos_y */);
            let __v = (m
                .r_f32((0x494080u32.wrapping_add(8)).wrapping_add(4 /* OMC5_JNT_PARAM::mRate */))
                * Ps2F32::from_i32(
                    (m.r_u16(
                        (0x494080u32.wrapping_add(8))
                            .wrapping_add(2 /* OMC5_JNT_PARAM::mNum */),
                    ) as i32) as i32,
                ));
            m.w_f32(__a, __v);
        }
        if ((m.r_u32(pOf.wrapping_add(4 /* OMC5_FREE::mpAa */)) as u32) != 0u32) {
            {
                let __t17 = (m.r_u32(pOf.wrapping_add(4 /* OMC5_FREE::mpAa */)))
                    .wrapping_add(off!(ACT_ATR_PARAM, Flags));
                {
                    let __a = __t17;
                    let __v = (((m.r_u16(__t17) as i32) | 2i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
        }
        {
            let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
            let __v = 2u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
    }
}

fn omc5_init_3f4040__omc5_flag_check(m: &mut Mem<'_>, mut no: u32) -> u32 {
    let mut p: u32 = 0u32;
    p = 0x552230u32.wrapping_add((no.wrapping_shr(5u32)).wrapping_mul(4));
    return (m.r_u32(p) & (1i32.wrapping_shl((no & 31u32)) as u32));
}

fn omc5_init_3f4040__omc5_adj_add(m: &mut Mem<'_>, mut pOm: u32) {
    let fp = m.enter(0x20);
    let mut pOf: u32 = 0u32;
    pOf = pOm.wrapping_add(off!(classOM, mOm_free));
    for __i in 0..16u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_f32(
        ((fp + 0) + 0),
        Ps2F32::from_bits(0xc1500000), /* -13.0 */
    );
    m.w_f32(((fp + 0) + 4), Ps2F32::from_bits(0x00000000) /* 0.0 */);
    m.w_f32(
        ((fp + 0) + 8),
        Ps2F32::from_bits(0xc1500000), /* -13.0 */
    );
    m.w_f32(
        ((fp + 0) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8((fp + 0x10) + __i, 0);
    }
    m.w_f32(
        ((fp + 0x10) + 0),
        Ps2F32::from_bits(0x41500000), /* 13.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 4),
        Ps2F32::from_bits(0x42480000), /* 50.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 8),
        Ps2F32::from_bits(0x41500000), /* 13.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    if ((m.r_u8(pOf.wrapping_add(0x10 /* OMC5_FREE::mAdd_flag */)) as i32) == 0i32) {
        let _ = {
            let __t1: u32 = 0x4c8a60u32;
            let __t2: u32 = pOm;
            let __t3: u32 = {
                let __a = pOm.wrapping_add(off!(classOM, mpFree));
                m.r_u32(__a)
            };
            let __t4: u32 = (pOm.wrapping_add(0x50 /* classOM::mModel */))
                .wrapping_add(0x40 /* classMODEL::mPos */);
            let __t5: i32 = ({
                let __a = (pOm.wrapping_add(0x50 /* classOM::mModel */))
                    .wrapping_add(0x62 /* classMODEL::mDir_y */);
                m.r_i16(__a)
            } as i32);
            let __t6: u32 = (fp + 0);
            let __t7: u32 = (fp + 0x10);
            let __t8: i32 = 0i32;
            let __t9: i32 = 0i32;
            (super::lcall(
                m,
                fp,
                0x20,
                0x1458b0,
                &[
                    rt::sx(__t1),
                    rt::sx(__t2),
                    rt::sx(__t3),
                    rt::sx(__t4),
                    __t5 as i64 as u64,
                    rt::sx(__t6),
                    rt::sx(__t7),
                    __t8 as i64 as u64,
                    __t9 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        let _ = {
            let __t10: u32 = 0x4c8ad0u32;
            let __t11: u32 = pOm;
            let __t12: u32 = ({
                let __a = pOm.wrapping_add(off!(classOM, mpFree));
                m.r_u32(__a)
            })
            .wrapping_add(0xc);
            let __t13: u32 = (pOm.wrapping_add(0x50 /* classOM::mModel */))
                .wrapping_add(0x40 /* classMODEL::mPos */);
            let __t14: i32 = ({
                let __a = (pOm.wrapping_add(0x50 /* classOM::mModel */))
                    .wrapping_add(0x62 /* classMODEL::mDir_y */);
                m.r_i16(__a)
            } as i32);
            let __t15: u32 = (fp + 0);
            let __t16: u32 = (fp + 0x10);
            let __t17: i32 = 16i32;
            let __t18: i32 = 0i32;
            (super::lcall(
                m,
                fp,
                0x20,
                0x1458b0,
                &[
                    rt::sx(__t10),
                    rt::sx(__t11),
                    rt::sx(__t12),
                    rt::sx(__t13),
                    __t14 as i64 as u64,
                    rt::sx(__t15),
                    rt::sx(__t16),
                    __t17 as i64 as u64,
                    __t18 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        m.w_u8(pOf.wrapping_add(0x10 /* OMC5_FREE::mAdd_flag */), 1u8);
    }
    m.leave(fp);
}

pub(super) fn run_3f4040(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        omc5_init_3f4040_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::ACT_ATR_PARAM, Act_kind) == 0x66);
    assert!(core::mem::offset_of!(sor_types::ACT_ATR_PARAM, Flags) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classOM, mOm_free) == 0x780);
    assert!(core::mem::offset_of!(sor_types::classOM, mpFree) == 0x76c);
};
