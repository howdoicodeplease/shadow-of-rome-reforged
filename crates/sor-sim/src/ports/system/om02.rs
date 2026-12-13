//! Draft translations of `om02` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `om02_init` at `0x1b2030` (460 bytes), from `om02/1b2030_om02_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om02_init_1b2030(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    om02_init_1b2030_body(&mut m, pOm)
}

fn om02_init_1b2030_body(m: &mut Mem<'_>, mut pOm: u32) {
    let fp = m.enter(0x10);
    let mut pOf: u32 = 0u32;
    pOf = pOm.wrapping_add(off!(classOM, mOm_free));
    for __i in 0..16u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_f32(((fp + 0) + 0), Ps2F32::from_bits(0x00000000) /* 0.0 */);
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
    {
        let __a = (pOm.wrapping_add(off!(classOM, mOm_free))).wrapping_add(1);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __t1: u32 = pOm;
        om02_init_1b2030__om02_adj_set(m, __t1)
    };
    {
        let __t2: u32 = pOm;
        let __t3: u32 = pOf;
        om02_init_1b2030__om02_cube_add(m, __t2, __t3)
    };
    {
        let __a = pOf.wrapping_add(0xc /* OM02_FREE::mpAtr */);
        let __v = {
            let __t4: u32 = 0x4e8080u32;
            let __t5: u8 = 1u8;
            let __t6: u8 = 1u8;
            let __t7: u8 = {
                let __a = pOm.wrapping_add(4 /* classOM::mKind */);
                m.r_u8(__a)
            };
            (super::lcall(
                m,
                fp,
                0x10,
                0x1d7b90,
                &[rt::sx(__t4), __t5 as u64, __t6 as u64, __t7 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(pOf.wrapping_add(0xc /* OM02_FREE::mpAtr */)) as u32) != 0u32) {
        {
            let __a = (m.r_u32(pOf.wrapping_add(0xc /* OM02_FREE::mpAtr */)))
                .wrapping_add(0x10 /* ACT_ATR_PARAM::mpOwner */);
            let __v = pOm;
            m.w_u32(__a, __v);
        }
    } else {
        {
            let __t8: u32 = 0x49e640u32;
            {
                let _ = super::lcall(m, fp, 0x10, 0x126f60, &[rt::sx(__t8)], &[]);
            }
        };
    }
    m.leave(fp);
}

fn om02_init_1b2030__om02_cube_add(m: &mut Mem<'_>, mut pOm: u32, mut pOf: u32) {
    let fp = m.enter(0x30);
    if (({
        let __a = pOm.wrapping_add(off!(classOM, mpFree));
        m.r_u32(__a)
    } as u32)
        != 0u32)
    {
        {
            let __a = pOf.wrapping_add(0x10 /* OM02_FREE::mpHandle0 */);
            let __v = {
                let __a = pOm.wrapping_add(off!(classOM, mpFree));
                m.r_u32(__a)
            };
            m.w_u32(__a, __v);
        }
        {
            let __a = pOf.wrapping_add(0x14 /* OM02_FREE::mpHandle1 */);
            let __v =
                (m.r_u32(pOf.wrapping_add(0x10 /* OM02_FREE::mpHandle0 */))).wrapping_add(0xc);
            m.w_u32(__a, __v);
        }
        {
            let __a = (fp + 0x20);
            let __v = {
                let __a = pOm.wrapping_add(0x90 /* classOM::mPos */);
                m.r_u32(__a)
            };
            m.w_u32(__a, __v);
        }
        {
            let __a = (fp + 0x20).wrapping_add(4);
            let __v = {
                let __a = (pOm.wrapping_add(0x90 /* classOM::mPos */)).wrapping_add(4);
                m.r_u32(__a)
            };
            m.w_u32(__a, __v);
        }
        {
            let __a = (fp + 0x20).wrapping_add(8);
            let __v = {
                let __a = (pOm.wrapping_add(0x90 /* classOM::mPos */)).wrapping_add(8);
                m.r_u32(__a)
            };
            m.w_u32(__a, __v);
        }
        m.w_f32(
            (fp + 0x20).wrapping_add(0xc),
            Ps2F32::from_bits(0x3f800000), /* 1.0 */
        );
        m.w_f32((fp + 0), Ps2F32::from_bits(0xc2c80000) /* -100.0 */);
        m.w_f32(
            (fp + 0).wrapping_add(4),
            Ps2F32::from_bits(0x00000000), /* 0.0 */
        );
        m.w_f32(
            (fp + 0).wrapping_add(8),
            Ps2F32::from_bits(0xc2be0000), /* -95.0 */
        );
        m.w_f32(
            (fp + 0).wrapping_add(0xc),
            Ps2F32::from_bits(0x3f800000), /* 1.0 */
        );
        m.w_f32((fp + 0x10), Ps2F32::from_bits(0x42c80000) /* 100.0 */);
        m.w_f32(
            (fp + 0x10).wrapping_add(4),
            Ps2F32::from_bits(0x435c0000), /* 220.0 */
        );
        m.w_f32(
            (fp + 0x10).wrapping_add(8),
            Ps2F32::from_bits(0x431b0000), /* 155.0 */
        );
        m.w_f32(
            (fp + 0x10).wrapping_add(0xc),
            Ps2F32::from_bits(0x3f800000), /* 1.0 */
        );
        let _ = {
            let __t1: u32 = 0x4c8a60u32;
            let __t2: u32 = pOm;
            let __t3: u32 = m.r_u32(pOf.wrapping_add(0x10 /* OM02_FREE::mpHandle0 */));
            let __t4: u32 = (fp + 0x20);
            let __t5: i32 = ({
                let __a = pOm.wrapping_add(0xb2 /* classOM::mDir_y */);
                m.r_i16(__a)
            } as i32);
            let __t6: u32 = (fp + 0);
            let __t7: u32 = (fp + 0x10);
            let __t8: i32 = 0i32;
            let __t9: i32 = 16i32;
            (super::lcall(
                m,
                fp,
                0x30,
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
            let __t12: u32 = m.r_u32(pOf.wrapping_add(0x14 /* OM02_FREE::mpHandle1 */));
            let __t13: u32 = (fp + 0x20);
            let __t14: i32 = ({
                let __a = pOm.wrapping_add(0xb2 /* classOM::mDir_y */);
                m.r_i16(__a)
            } as i32);
            let __t15: u32 = (fp + 0);
            let __t16: u32 = (fp + 0x10);
            let __t17: i32 = 16i32;
            let __t18: i32 = 16i32;
            (super::lcall(
                m,
                fp,
                0x30,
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
    }
    m.leave(fp);
}

fn om02_init_1b2030__om02_adj_set(m: &mut Mem<'_>, mut pOm: u32) {
    let fp = m.enter(0x20);
    for __i in 0..16u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_f32(
        ((fp + 0) + 0),
        Ps2F32::from_bits(0x43480000), /* 200.0 */
    );
    m.w_f32(
        ((fp + 0) + 4),
        Ps2F32::from_bits(0x437a0000), /* 250.0 */
    );
    m.w_f32(
        ((fp + 0) + 8),
        Ps2F32::from_bits(0x43480000), /* 200.0 */
    );
    m.w_f32(
        ((fp + 0) + 0xc),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    for __i in 0..16u32 {
        m.w_u8((fp + 0x10) + __i, 0);
    }
    m.w_f32(
        ((fp + 0x10) + 0),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 4),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 8),
        Ps2F32::from_bits(0xc2480000), /* -50.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 0xc),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    let _ = {
        let __t1: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj */);
        let __t2: u32 = pOm;
        let __t3: i32 = 1i32;
        let __t4: u32 = 0x1060u32;
        (super::lcall(
            m,
            fp,
            0x20,
            0x1720d0,
            &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t5: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj */);
        let __t6: u32 = (fp + 0);
        let __t7: u32 = 0x0u32;
        let __t8: u32 = (fp + 0x10);
        (super::lcall(
            m,
            fp,
            0x20,
            0x171ef0,
            &[rt::sx(__t5), rt::sx(__t6), rt::sx(__t7), rt::sx(__t8)],
            &[],
        )
        .0 as u32)
    };
    m.leave(fp);
}

pub(super) fn run_1b2030(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om02_init_1b2030_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classOM, mOm_free) == 0x780);
    assert!(core::mem::offset_of!(sor_types::classOM, mpFree) == 0x76c);
};
