//! Draft translations of `ctrl01` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `parts_break` at `0x29b490` (300 bytes), from `ctrl01/29b490_parts_break.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn parts_break_29b490(g: &mut dyn Guest, pCtrl: u32) {
    let mut m = Mem::new(g);
    parts_break_29b490_body(&mut m, pCtrl)
}

fn parts_break_29b490_body(m: &mut Mem<'_>, mut pCtrl: u32) {
    let fp = m.enter(0x10);
    let mut pCf: u32 = 0u32;
    let mut i: i32 = 0i32;
    pCf = m.r_u32(pCtrl.wrapping_add(off!(classCTRL, mpFree)));
    i = 11i32;
    'l0: loop {
        m.step();
        if !(i < 20i32) {
            break;
        }
        {
            let __t1: u32 = ({
                let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
                    .wrapping_add(0xe0 /* classOM::pMtx */);
                m.r_u32(__a)
            })
            .wrapping_add((i as u32).wrapping_mul(0x40));
            let __t2: u32 = {
                let __a = (({
                    let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
                        .wrapping_add(0xd0 /* classOM::pJnt */);
                    m.r_u32(__a)
                })
                .wrapping_add((i as u32).wrapping_mul(0xe0)))
                .wrapping_add(0xd0 /* JNT_WK::pParent_mtx */);
                m.r_u32(__a)
            };
            let __t3: u32 = ({ let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm)))).wrapping_add(0xd0 /* classOM::pJnt */); m.r_u32(__a) }).wrapping_add((i as u32).wrapping_mul(0xe0)) /* JNT_WK::mLocal */;
            {
                let _ = super::lcall(
                    m,
                    fp,
                    0x10,
                    0x103030,
                    &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)],
                    &[],
                );
            }
        };
        m.w_f32((fp + 0), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        m.w_f32(
            (fp + 0).wrapping_add(4),
            Ps2F32::from_bits(0x00000000), /* 0.0 */
        );
        {
            let __a = (fp + 0).wrapping_add(8);
            let __v = (Ps2F32::from_bits(0x3dcccccd) /* 0.1 */ * m.r_f32(pCtrl.wrapping_add(0x248 /* classCTRL::mSpeed */)));
            m.w_f32(__a, __v);
        }
        m.w_f32(
            (fp + 0).wrapping_add(0xc),
            Ps2F32::from_bits(0x3f800000), /* 1.0 */
        );
        {
            let __t4: u32 = (fp + 0);
            let __t5: u32 = (fp + 0);
            let __t6: i16 = m.r_i16(pCtrl.wrapping_add(0xb2 /* classCTRL::mRot_y */));
            {
                let _ = super::lcall(
                    m,
                    fp,
                    0x10,
                    0x132390,
                    &[rt::sx(__t4), rt::sx(__t5), __t6 as i64 as u64],
                    &[],
                );
            }
        };
        {
            let __t7: u32 = {
                let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
                    .wrapping_add(0x234 /* classOM::pPhysics */);
                m.r_u32(__a)
            };
            let __t8: u32 = (i as u32);
            let __t9: u32 = (fp + 0);
            let __t10: Ps2F32 = Ps2F32::from_bits(0x3f4ccccd) /* 0.8 */;
            {
                let _ = super::lcall(
                    m,
                    fp,
                    0x10,
                    0x32c340,
                    &[rt::sx(__t7), rt::sx(__t8), rt::sx(__t9)],
                    &[__t10],
                );
            }
        };
        i = i.wrapping_add(1i32);
    }
    {
        let __t11 = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
            .wrapping_add(0x50 /* classOM::mFlag */);
        {
            let __a = __t11;
            let __v = (m.r_u32(__t11) | 32u32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t12 = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
            .wrapping_add(0x28c /* classOM::m28c */);
        {
            let __a = __t12;
            let __v = (m.r_u32(__t12) | 1u32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
            .wrapping_add(0x248 /* classOM::m248 */);
        let __v = 0i32;
        m.w_i32(__a, __v);
    }
    m.w_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l)), 0i32);
    m.w_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r)), 0i32);
    m.leave(fp);
}

pub(super) fn run_29b490(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        parts_break_29b490_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, life_l) == 0x38);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, life_r) == 0x34);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pOm) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classCTRL, mpFree) == 0x3a4);
};

/// `ctrl01_move_main` at `0x29c150` (13064 bytes), from `ctrl01/29c150_ctrl01_move_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - unsigned int to float conversion (sequence unverified)
pub fn ctrl01_move_main_29c150(g: &mut dyn Guest, pCtrl: u32) {
    let mut m = Mem::new(g);
    ctrl01_move_main_29c150_body(&mut m, pCtrl)
}

fn ctrl01_move_main_29c150_body(m: &mut Mem<'_>, mut pCtrl: u32) {
    let fp = m.enter(0x90);
    let mut pCf: u32 = 0u32;
    let mut pCf2: u32 = 0u32;
    let mut pTc2: u32 = 0u32;
    let mut pChar: u32 = 0u32;
    let mut pOm: u32 = 0u32;
    let mut pEm: u32 = 0u32;
    let mut pWep: u32 = 0u32;
    let mut pHit: u32 = 0u32;
    let mut pList: u32 = 0u32;
    let mut wheel_break_flg: u32 = 0u32;
    let mut attr: i32 = 0i32;
    let mut d0: i32 = 0i32;
    let mut dir_y0: i32 = 0i32;
    let mut dir_y1: i32 = 0i32;
    let mut dist: Ps2F32 = Ps2F32::ZERO;
    let mut spd_x: Ps2F32 = Ps2F32::ZERO;
    let mut spd_z: Ps2F32 = Ps2F32::ZERO;
    let mut spd_max: Ps2F32 = Ps2F32::ZERO;
    let mut spd_add: Ps2F32 = Ps2F32::ZERO;
    let mut spd_adj: Ps2F32 = Ps2F32::ZERO;
    let mut bet_dist: Ps2F32 = Ps2F32::ZERO;
    let mut pTarget_om: u32 = 0u32;
    let mut pTarget_om_free: u32 = 0u32;
    let mut pTc: u32 = 0u32;
    let mut pTf: u32 = 0u32;
    let mut pTe: u32 = 0u32;
    let mut shock_value: i32 = 0i32;
    let mut shock_hosei: Ps2F32 = Ps2F32::ZERO;
    let mut pTarget_om_2: u32 = 0u32;
    let mut pTc_2: u32 = 0u32;
    let mut pTf_2: u32 = 0u32;
    let mut pTe_2: u32 = 0u32;
    let mut damage_rate: Ps2F32 = Ps2F32::ZERO;
    let mut damage_rate_2: Ps2F32 = Ps2F32::ZERO;
    let mut speed_up_flg: u32 = 0u32;
    let mut speed_down_flg: u32 = 0u32;
    let mut spd_id: i32 = 0i32;
    let mut stamina_flag: i32 = 0i32;
    let mut speed_c: Ps2F32 = Ps2F32::ZERO;
    let mut naiseki: Ps2F32 = Ps2F32::ZERO;
    let mut pOf: u32 = 0u32;
    let mut dir: i16 = 0i16;
    let mut pTf_3: u32 = 0u32;
    let mut spd: Ps2F32 = Ps2F32::ZERO;
    let mut t: Ps2F32 = Ps2F32::ZERO;
    let mut m_: Ps2F32 = Ps2F32::ZERO;
    let mut t_2: Ps2F32 = Ps2F32::ZERO;
    let mut m__2: Ps2F32 = Ps2F32::ZERO;
    let mut a: Ps2F32 = Ps2F32::ZERO;
    let mut wep_dist0: Ps2F32 = Ps2F32::ZERO;
    let mut wep_dist1: Ps2F32 = Ps2F32::ZERO;
    let mut i: i32 = 0i32;
    let mut sx: Ps2F32 = Ps2F32::ZERO;
    let mut r: Ps2F32 = Ps2F32::ZERO;
    pCf = m.r_u32(pCtrl.wrapping_add(off!(classCTRL, mpFree)));
    attr = 0i32;
    pCf2 = {
        let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pRace_ctrl))))
            .wrapping_add(off!(classCTRL, mpFree));
        m.r_u32(__a)
    };
    pChar = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar)));
    pOm = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm)));
    {
        let __a = 0x4b1d0cu32;
        let __v = (if ((m.r_u8(pChar.wrapping_add(off!(classWORK_CORE, mGroup))) as i32) == 0i32) {
            1i32
        } else {
            0i32
        });
        m.w_i32(__a, __v);
    }
    wheel_break_flg = 0u32;
    dist = {
        let __t1: u32 = pCtrl;
        m.call(0x29b5c0, &[rt::sx(__t1)], &[]).1
    };
    m.w_i8(
        pCf.wrapping_add(off!(CTRL01_FREE, level)),
        ((if dist.ps2_eq(Ps2F32::from_bits(0x00000000) /* 0.0 */) {
            0i32
        } else {
            (if dist.ps2_lt(Ps2F32::from_bits(0x447a0000) /* 1000.0 */) {
                1i32
            } else {
                (if dist.ps2_lt(Ps2F32::from_bits(0x44fa0000) /* 2000.0 */) {
                    2i32
                } else {
                    (if dist.ps2_lt(Ps2F32::from_bits(0x459c4000) /* 5000.0 */) {
                        3i32
                    } else {
                        (if dist.ps2_lt(Ps2F32::from_bits(0x461c4000) /* 10000.0 */) {
                            4i32
                        } else {
                            (if dist.ps2_lt(Ps2F32::from_bits(0x469c4000) /* 20000.0 */) {
                                5i32
                            } else {
                                (if dist.ps2_lt(Ps2F32::from_bits(0x479c4000) /* 80000.0 */) {
                                    6i32
                                } else {
                                    7i32
                                })
                            })
                        })
                    })
                })
            })
        }) as i8),
    );
    if ((m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, level))) as i32) == 0i32) {
        if ((m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, top_keep_time))) as i32) < 200i32) {
            {
                let __t2 = pCf.wrapping_add(off!(CTRL01_FREE, top_keep_time));
                {
                    let __a = __t2;
                    let __v = ((m.r_u8(__t2) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
        }
    } else {
        m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, top_keep_time)), 0u8);
    }
    dir_y0 = (((Ps2F32::from_bits(0x4422f983) /* 651.8986 */ * {
        let __t3: Ps2F32 = ({ let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel))).wrapping_add(0x40 /* classMODEL_BASE::mPos_x */); m.r_f32(__a) } - { let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel))).wrapping_add(0x50 /* classMODEL_BASE::mOld_x */); m.r_f32(__a) });
        let __t4: Ps2F32 = ({ let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel))).wrapping_add(0x48 /* classMODEL_BASE::mPos_z */); m.r_f32(__a) } - { let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel))).wrapping_add(0x58 /* classMODEL_BASE::mOld_z */); m.r_f32(__a) });
        m.call(0x11f840, &[], &[__t3, __t4]).1
    }).to_i32() as i32) & 0xfffi32);
    dir_y0 = {
        let __t5: i32 = ((m.r_i16(
            (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */),
        ) as i32)
            .wrapping_sub(dir_y0))
        .wrapping_add(0x800i32);
        (m.call(0x131c60, &[__t5 as i64 as u64], &[]).0 as i32)
    };
    if (({
        let __a = pOm.wrapping_add(off!(classCHARACTER, mScr_adj_flag));
        m.r_i32(__a)
    } < 0i32)
        || ({
            let __a = pOm.wrapping_add(off!(classCHARACTER, mObj_adj_flag));
            m.r_i32(__a)
        } != 0))
    {
        if (dir_y0 > 0i32) {
            dir_y1 = 0x400i32.wrapping_sub((dir_y0 & 0xfffi32));
            dir_y1 = (if (dir_y1 < 0i32) {
                dir_y1.wrapping_neg()
            } else {
                dir_y1
            });
            if (dir_y1 > 0x200i32) {
                dir_y1 = 0x200i32;
            }
            spd_x = (-(m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */))));
            if (Ps2F32::from_bits(0x00000000)/* 0.0 */).ps2_lt(spd_x) {
                spd_x = Ps2F32::from_bits(0x00000000) /* 0.0 */;
            }
            {
                let __a = pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                let __v = (spd_x
                    - ((m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))
                        * Ps2F32::from_i32(dir_y1 as i32))
                        / Ps2F32::from_bits(0x45800000)/* 4096.0 */));
                m.w_f32(__a, __v);
            }
            if (m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */)))
                .ps2_lt(Ps2F32::from_bits(0xc1200000) /* -10.0 */)
            {
                m.w_f32(
                    pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */),
                    Ps2F32::from_bits(0xc1200000), /* -10.0 */
                );
            }
            if (Ps2F32::from_bits(0x00000000)/* 0.0 */)
                .ps2_lt(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))
            {
                {
                    let __a = pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x));
                    let __v = (Ps2F32::from_bits(0x3f666666) /* 0.9 */ * (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))));
                    m.w_f32(__a, __v);
                }
            }
        } else {
            dir_y1 = 0xc00i32.wrapping_sub((dir_y0 & 0xfffi32));
            dir_y1 = (if (dir_y1 < 0i32) {
                dir_y1.wrapping_neg()
            } else {
                dir_y1
            });
            if (dir_y1 > 0x200i32) {
                dir_y1 = 0x200i32;
            }
            spd_x = (-(m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */))));
            if spd_x.ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */) {
                spd_x = Ps2F32::from_bits(0x00000000) /* 0.0 */;
            }
            {
                let __a = pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                let __v = (spd_x
                    + ((m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))
                        * Ps2F32::from_i32(dir_y1 as i32))
                        / Ps2F32::from_bits(0x45800000)/* 4096.0 */));
                m.w_f32(__a, __v);
            }
            if (Ps2F32::from_bits(0x41200000)/* 10.0 */)
                .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */)))
            {
                m.w_f32(
                    pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */),
                    Ps2F32::from_bits(0x41200000), /* 10.0 */
                );
            }
            if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))
                .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
            {
                {
                    let __a = pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x));
                    let __v = (Ps2F32::from_bits(0x3f666666) /* 0.9 */ * (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))));
                    m.w_f32(__a, __v);
                }
            }
        }
        if (({
            let __a = pOm.wrapping_add(off!(classCHARACTER, mObj_adj_flag));
            m.r_i32(__a)
        } & 8i32)
            != 0)
        {
            pTarget_om = {
                let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mAdj_obj)))
                    .wrapping_add(off!(classADJ_OBJ, mpOm_adr));
                m.r_u32(__a)
            };
            if (((pTarget_om != 0)
                && (({
                    let __a = pTarget_om.wrapping_add(off!(classWORK_CORE, mId));
                    m.r_u8(__a)
                } as i32)
                    != ({
                        let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
                            .wrapping_add(off!(classWORK_CORE, mId));
                        m.r_u8(__a)
                    } as i32)))
                && (((({
                    let __a = pTarget_om.wrapping_add(off!(classWORK_CORE, mId));
                    m.r_u8(__a)
                } as i32)
                    == 67i32)
                    || (({
                        let __a = pTarget_om.wrapping_add(off!(classWORK_CORE, mId));
                        m.r_u8(__a)
                    } as i32)
                        == 11i32))
                    || (({
                        let __a = pTarget_om.wrapping_add(off!(classWORK_CORE, mId));
                        m.r_u8(__a)
                    } as i32)
                        == 37i32)))
            {
                pTc = {
                    let __a = ({
                        let __a = pTarget_om.wrapping_add(off!(classOM, mpFree));
                        m.r_u32(__a)
                    })
                    .wrapping_add(off!(OM0A_FREE, pParent));
                    m.r_u32(__a)
                };
                pTf = m.r_u32(pTc.wrapping_add(off!(classCTRL, mpFree)));
                if (pTc != 0) {
                    if {
                        let __t6: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                        ctrl01_move_main_29c150__se_area_check(m, __t6)
                    } {
                        {
                            let __t7: u32 = 0x50a0b00u32;
                            let __t8: u32 = 0u32;
                            let __t9: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t10: u32 = 0u32;
                            let __t11: i8 = 0i8;
                            let __t12: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t7),
                                        rt::sx(__t8),
                                        rt::sx(__t9),
                                        rt::sx(__t10),
                                        __t11 as i64 as u64,
                                        __t12 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    {
                        let __a = pTf.wrapping_add(off!(CTRL01_FREE, push_group));
                        let __v = {
                            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                .wrapping_add(off!(classWORK_CORE, mGroup));
                            m.r_u8(__a)
                        };
                        m.w_u8(__a, __v);
                    }
                    if (Ps2F32::from_bits(0x3f800000)/* 1.0 */).ps2_lt(
                        (if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x))))
                            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                        {
                            (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)))))
                        } else {
                            m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)))
                        }),
                    ) {
                        if (if (m.r_f32(pTf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx))))
                            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                        {
                            (-(m.r_f32(pTf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))))
                        } else {
                            m.r_f32(pTf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))
                        })
                        .ps2_lt(Ps2F32::from_bits(0x3f800000) /* 1.0 */)
                        {
                            {
                                let __t13 = pTf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx));
                                {
                                    let __a = __t13;
                                    let __v = (m.r_f32(__t13)
                                        + (m.r_f32(
                                            pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)),
                                        ) * {
                                            let __a =
                                                0x45b110u32.wrapping_add(
                                                    (m.r_i8(pCf.wrapping_add(off!(
                                                        CTRL01_FREE,
                                                        chariot_kind
                                                    )))
                                                        as u32)
                                                        .wrapping_mul(4),
                                                );
                                            m.r_f32(__a)
                                        }));
                                    m.w_f32(__a, __v);
                                }
                            }
                            m.w_f32(
                                pTf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)),
                                Ps2F32::from_bits(0x00000000), /* 0.0 */
                            );
                            m.w_i16(pTf.wrapping_add(off!(CTRL01_FREE, slide_dir)), 0i16);
                            m.w_i8(pTf.wrapping_add(off!(CTRL01_FREE, slide_timer)), (-16i8));
                            m.w_u8(pTf.wrapping_add(off!(CTRL01_FREE, attacked_timer)), 30u8);
                            {
                                let __t14 =
                                    pTc.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                {
                                    let __a = __t14;
                                    let __v =
                                        (m.r_f32(__t14) * Ps2F32::from_bits(0x3f4ccccd)/* 0.8 */);
                                    m.w_f32(__a, __v);
                                }
                            }
                            if ((({
                                let __a = pTarget_om.wrapping_add(off!(classWORK_CORE, mId));
                                m.r_u8(__a)
                            } as i32)
                                != 37i32)
                                && (({
                                    let __a = pTarget_om.wrapping_add(off!(classCHARACTER, mLife));
                                    m.r_i16(__a)
                                } as i32)
                                    >= 0i32))
                            {
                                let _ = {
                                    let __t15: u32 =
                                        m.r_u32(pTf.wrapping_add(off!(CTRL01_FREE, pChar)));
                                    let __t16: i32 = 0i32;
                                    (m.call(0x2b2c30, &[rt::sx(__t15), __t16 as i64 as u64], &[])
                                        .0 as i32)
                                };
                            }
                            {
                                let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                    .wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                                let __v = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                m.w_f32(__a, __v);
                            }
                            m.w_f32(
                                pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)),
                                Ps2F32::from_bits(0x00000000), /* 0.0 */
                            );
                            {
                                let __t17 = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                                {
                                    let __a = __t17;
                                    let __v =
                                        (m.r_f32(__t17) * Ps2F32::from_bits(0xbf000000)/* -0.5 */);
                                    m.w_f32(__a, __v);
                                }
                            }
                            {
                                let __a = pCf.wrapping_add(off!(CTRL01_FREE, slide_dir));
                                let __v = ((m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, slide_dir)))
                                    as i32)
                                    .wrapping_neg()
                                    as i16);
                                m.w_i16(__a, __v);
                            }
                            let _ = {
                                let __t18: u32 = 0x4fe920u32;
                                let __t19: i32 = (-1i32);
                                let __t20: i32 = 0i32;
                                let __t21: i32 = (-1i32);
                                let __t22: u8 = 64u8;
                                (m.call(
                                    0x1fc6a0,
                                    &[
                                        rt::sx(__t18),
                                        __t19 as i64 as u64,
                                        __t20 as i64 as u64,
                                        __t21 as i64 as u64,
                                        __t22 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                        }
                    } else {
                        if ({
                            let __t23: u32 = ((m
                                .r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                            .wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t24: i16 = {
                                let __a = ((m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                    .wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */);
                                m.r_i16(__a)
                            };
                            let __t25: u32 = ((m
                                .r_u32(pTf.wrapping_add(off!(CTRL01_FREE, pChar))))
                            .wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            ctrl01_move_main_29c150__side_check(m, __t23, __t24, __t25)
                        } > 0i32)
                        {
                            m.w_f32(
                                pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)),
                                Ps2F32::from_bits(0x40a00000), /* 5.0 */
                            );
                        } else {
                            m.w_f32(
                                pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)),
                                Ps2F32::from_bits(0xc0a00000), /* -5.0 */
                            );
                        }
                    }
                }
            }
        }
        if ({
            let __a = pOm.wrapping_add(off!(classCHARACTER, mScr_adj_flag));
            m.r_i32(__a)
        } < 0i32)
        {
            m.w_f32(
                pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)),
                Ps2F32::from_bits(0x00000000), /* 0.0 */
            );
            if !(m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_group))) != 0) {
                {
                    let __t26 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                    {
                        let __a = __t26;
                        let __v = (m.r_f32(__t26) * Ps2F32::from_bits(0x3f666666)/* 0.9 */);
                        m.w_f32(__a, __v);
                    }
                }
            }
            spd_z = m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
            if (({
                let __a = pOm.wrapping_add(off!(classWORK_CORE, mId));
                m.r_u8(__a)
            } as i32)
                != 37i32)
            {
                if ((dir_y0 > 0x300i32) && (dir_y0 < 0x800i32)) {
                    {
                        let __t27: u32 = (({
                            let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(off!(classMODEL_BASE, mpWmat));
                            m.r_u32(__a)
                        })
                        .wrapping_add(0x100))
                        .wrapping_add(0x30);
                        let __t28: i16 = (dir_y0 as i16);
                        {
                            let _ = m.call(0x1cdb50, &[rt::sx(__t27), __t28 as i64 as u64], &[]);
                        }
                    };
                    if (!(m.r_i32(0x4b1d0cu32) != 0) || !((m.r_i32(0x4be564u32) & 0x800i32) != 0)) {
                        if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) > 0i32) {
                            if ({
                                {
                                    let __t29 = pCf.wrapping_add(off!(CTRL01_FREE, life_r));
                                    {
                                        let __a = __t29;
                                        let __v = (m.r_i32(__t29)).wrapping_sub(
                                            (((Ps2F32::from_bits(0x3f000000) /* 0.5 */ * spd_z)
                                                / Ps2F32::from_bits(0x40000000)/* 2.0 */)
                                            .to_i32()
                                                as i32),
                                        );
                                        m.w_i32(__a, __v);
                                    }
                                }
                                let __t30: i32 =
                                    m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r)));
                                __t30
                            } < 0i32)
                            {
                                m.w_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r)), 0i32);
                                wheel_break_flg = 1u32;
                            }
                        }
                    }
                }
                if ((dir_y0 < (-768i32)) && (dir_y0 > (-2048i32))) {
                    {
                        let __t31: u32 = (({
                            let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(off!(classMODEL_BASE, mpWmat));
                            m.r_u32(__a)
                        })
                        .wrapping_add(0x140))
                        .wrapping_add(0x30);
                        let __t32: i16 = (dir_y0 as i16);
                        {
                            let _ = m.call(0x1cdb50, &[rt::sx(__t31), __t32 as i64 as u64], &[]);
                        }
                    };
                    if (!(m.r_i32(0x4b1d0cu32) != 0) || !((m.r_i32(0x4be564u32) & 0x800i32) != 0)) {
                        if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) > 0i32) {
                            if ({
                                {
                                    let __t33 = pCf.wrapping_add(off!(CTRL01_FREE, life_l));
                                    {
                                        let __a = __t33;
                                        let __v = (m.r_i32(__t33)).wrapping_sub(
                                            (((Ps2F32::from_bits(0x3f000000) /* 0.5 */ * spd_z)
                                                / Ps2F32::from_bits(0x40000000)/* 2.0 */)
                                            .to_i32()
                                                as i32),
                                        );
                                        m.w_i32(__a, __v);
                                    }
                                }
                                let __t34: i32 =
                                    m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l)));
                                __t34
                            } < 0i32)
                            {
                                m.w_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l)), 0i32);
                                wheel_break_flg = 1u32;
                            }
                        }
                    }
                }
            }
            dir_y1 = (if (dir_y0 < 0i32) {
                dir_y0.wrapping_neg()
            } else {
                dir_y0
            })
            .wrapping_add(0x200i32);
            if (dir_y1 > 0x400i32) {
                dir_y1 = 0x400i32;
            }
            if ((m.r_i8(pCf2.wrapping_add(off!(CTRL02_FREE, race_no))) as i32) == 5i32) {
                shock_value = (if (dir_y0 < 0i32) {
                    dir_y0.wrapping_neg()
                } else {
                    dir_y0
                });
                if (shock_value > 0x1f4i32) {
                    shock_value = 0x1f4i32;
                }
                {
                    let __t35 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                    {
                        let __a = __t35;
                        let __v = (m.r_f32(__t35)
                            * ((Ps2F32::from_bits(0x459c4000) /* 5000.0 */ - Ps2F32::from_i32(shock_value as i32))
                                / Ps2F32::from_bits(0x459c4000)/* 5000.0 */));
                        m.w_f32(__a, __v);
                    }
                }
            } else {
                shock_value = (if (dir_y0 < 0i32) {
                    dir_y0.wrapping_neg()
                } else {
                    dir_y0
                });
                if (shock_value > 0x1f4i32) {
                    shock_value = 0x1f4i32;
                }
                {
                    let __t36 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                    {
                        let __a = __t36;
                        let __v = (m.r_f32(__t36)
                            * (Ps2F32::from_i32(dir_y1.wrapping_mul(dir_y1) as i32)
                                / Ps2F32::from_bits(0x49800000)/* 1048576.0 */));
                        m.w_f32(__a, __v);
                    }
                }
            }
            if ((m.r_i32(0x4b1d0cu32) != 0)
                || !(m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_group))) != 0))
            {
                shock_hosei = Ps2F32::from_bits(0x40a00000) /* 5.0 */;
            } else {
                shock_hosei = Ps2F32::from_bits(0x3f000000) /* 0.5 */;
            }
            shock_value = (((((spd_z * shock_hosei) * (Ps2F32::from_bits(0x48742400) /* 250000.0 */ - Ps2F32::from_i32(shock_value.wrapping_mul(shock_value) as i32))) / Ps2F32::from_bits(0x48742400) /* 250000.0 */) + (((Ps2F32::from_bits(0x44160000) /* 600.0 */ - Ps2F32::from_i32(shock_value as i32)) / Ps2F32::from_bits(0x44960000) /* 1200.0 */) * (spd_z * shock_hosei))).to_i32() as i32);
            if (!(m.r_i32(0x4b1d0cu32) != 0) || !((m.r_i32(0x4be564u32) & 0x800i32) != 0)) {
                {
                    let __t37 = pCf.wrapping_add(off!(CTRL01_FREE, life_body));
                    {
                        let __a = __t37;
                        let __v = ((m.r_i16(__t37) as i32)
                            .wrapping_sub(((shock_value as i16) as i32))
                            as i16);
                        m.w_i16(__a, __v);
                    }
                }
            }
            if (Ps2F32::from_bits(0x41800000)/* 16.0 */).ps2_le(spd_z) {
                if {
                    let __t38: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    ctrl01_move_main_29c150__se_area_check(m, __t38)
                } {
                    {
                        let __t39: u32 = 0x50a0b00u32;
                        let __t40: u32 = 0u32;
                        let __t41: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                        let __t42: u32 = 0u32;
                        let __t43: i8 = 0i8;
                        let __t44: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t39),
                                    rt::sx(__t40),
                                    rt::sx(__t41),
                                    rt::sx(__t42),
                                    __t43 as i64 as u64,
                                    __t44 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    if (m.r_i32(0x4b1d0cu32) != 0) {
                        {
                            let __t45: u32 = 0x20a0b00u32;
                            let __t46: u32 = 0u32;
                            let __t47: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t48: u32 = 0u32;
                            let __t49: i8 = 0i8;
                            let __t50: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t45),
                                        rt::sx(__t46),
                                        rt::sx(__t47),
                                        rt::sx(__t48),
                                        __t49 as i64 as u64,
                                        __t50 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    } else {
                        {
                            let __t51: u32 = 0x30a0b00u32;
                            let __t52: u32 = 0u32;
                            let __t53: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t54: u32 = 0u32;
                            let __t55: i8 = 0i8;
                            let __t56: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t51),
                                        rt::sx(__t52),
                                        rt::sx(__t53),
                                        rt::sx(__t54),
                                        __t55 as i64 as u64,
                                        __t56 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
                if (m.r_i32(0x4b1d0cu32) != 0) {
                    if !((m.r_i32(0x4be564u32) & 0x800i32) != 0) {
                        if ((if (dir_y0 < 0i32) {
                            dir_y0.wrapping_neg()
                        } else {
                            dir_y0
                        }) < 0x100i32)
                        {
                            {
                                let __t57 = pCf.wrapping_add(off!(CTRL01_FREE, life_body));
                                {
                                    let __a = __t57;
                                    let __v = ((m.r_i16(__t57) as i32).wrapping_sub(
                                        ((rt::div_s32(
                                            {
                                                let __a = 0x45b100u32.wrapping_add(
                                                    (m.r_i8(pCf.wrapping_add(off!(
                                                        CTRL01_FREE,
                                                        chariot_kind
                                                    )))
                                                        as u32)
                                                        .wrapping_mul(4),
                                                );
                                                m.r_i32(__a)
                                            },
                                            16i32,
                                        ) as i16) as i32),
                                    ) as i16);
                                    m.w_i16(__a, __v);
                                }
                            }
                        }
                    }
                    {
                        let __t58: u32 = 0x4bc400u32;
                        let __t59: i32 = 0i32;
                        let __t60: u16 = 10u16;
                        {
                            let _ = m.call(
                                0x12d000,
                                &[rt::sx(__t58), __t59 as i64 as u64, __t60 as u64],
                                &[],
                            );
                        }
                    };
                    {
                        let __t61: u32 = 0x4bc400u32;
                        let __t62: i32 = 0i32;
                        let __t63: u8 = 90u8;
                        let __t64: u8 = 50u8;
                        let __t65: u16 = 20u16;
                        {
                            let _ = m.call(
                                0x12d070,
                                &[
                                    rt::sx(__t61),
                                    __t62 as i64 as u64,
                                    __t63 as u64,
                                    __t64 as u64,
                                    __t65 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                } else {
                    if !(m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_group))) != 0) {
                        if ((if (dir_y0 < 0i32) {
                            dir_y0.wrapping_neg()
                        } else {
                            dir_y0
                        }) < 0x100i32)
                        {
                            {
                                let __t66 = pCf.wrapping_add(off!(CTRL01_FREE, life_body));
                                {
                                    let __a = __t66;
                                    let __v = ((m.r_i16(__t66) as i32).wrapping_sub(
                                        (({
                                            let __a =
                                                0x45b100u32.wrapping_add(
                                                    (m.r_i8(pCf.wrapping_add(off!(
                                                        CTRL01_FREE,
                                                        chariot_kind
                                                    )))
                                                        as u32)
                                                        .wrapping_mul(4),
                                                );
                                            m.r_i32(__a)
                                        } as i16) as i32),
                                    ) as i16);
                                    m.w_i16(__a, __v);
                                }
                            }
                        } else {
                            if ((if (dir_y0 < 0i32) {
                                dir_y0.wrapping_neg()
                            } else {
                                dir_y0
                            }) < 0x200i32)
                            {
                                {
                                    let __t67 = pCf.wrapping_add(off!(CTRL01_FREE, life_body));
                                    {
                                        let __a = __t67;
                                        let __v = ((m.r_i16(__t67) as i32).wrapping_sub(
                                            ((rt::div_s32(
                                                {
                                                    let __a = 0x45b100u32.wrapping_add(
                                                        (m.r_i8(pCf.wrapping_add(off!(
                                                            CTRL01_FREE,
                                                            chariot_kind
                                                        )))
                                                            as u32)
                                                            .wrapping_mul(4),
                                                    );
                                                    m.r_i32(__a)
                                                },
                                                2i32,
                                            ) as i16)
                                                as i32),
                                        )
                                            as i16);
                                        m.w_i16(__a, __v);
                                    }
                                }
                            }
                        }
                        if (Ps2F32::from_bits(0x3f800000)/* 1.0 */).ps2_lt(
                            (if ({
                                let __a = ({
                                    let __a = (m
                                        .r_u32(pCf2.wrapping_add(off!(CTRL02_FREE, pPlayer))))
                                    .wrapping_add(off!(classCTRL, mpFree));
                                    m.r_u32(__a)
                                })
                                .wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                                m.r_f32(__a)
                            })
                            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                            {
                                (-({
                                    let __a = ({
                                        let __a = (m
                                            .r_u32(pCf2.wrapping_add(off!(CTRL02_FREE, pPlayer))))
                                        .wrapping_add(off!(classCTRL, mpFree));
                                        m.r_u32(__a)
                                    })
                                    .wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                                    m.r_f32(__a)
                                }))
                            } else {
                                {
                                    let __a = ({
                                        let __a = (m
                                            .r_u32(pCf2.wrapping_add(off!(CTRL02_FREE, pPlayer))))
                                        .wrapping_add(off!(classCTRL, mpFree));
                                        m.r_u32(__a)
                                    })
                                    .wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                                    m.r_f32(__a)
                                }
                            }),
                        ) {
                            let _ = {
                                let __t68: u32 = 0x4fe920u32;
                                let __t69: i32 = (-1i32);
                                let __t70: i32 = 0i32;
                                let __t71: i32 = (-1i32);
                                let __t72: u8 = 64u8;
                                (m.call(
                                    0x1fc6a0,
                                    &[
                                        rt::sx(__t68),
                                        __t69 as i64 as u64,
                                        __t70 as i64 as u64,
                                        __t71 as i64 as u64,
                                        __t72 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            {
                                let __a = ({
                                    let __a = (m
                                        .r_u32(pCf2.wrapping_add(off!(CTRL02_FREE, pPlayer))))
                                    .wrapping_add(off!(classCTRL, mpFree));
                                    m.r_u32(__a)
                                })
                                .wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                                let __v = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                m.w_f32(__a, __v);
                            }
                            {
                                let __a = ({
                                    let __a = (m
                                        .r_u32(pCf2.wrapping_add(off!(CTRL02_FREE, pPlayer))))
                                    .wrapping_add(off!(classCTRL, mpFree));
                                    m.r_u32(__a)
                                })
                                .wrapping_add(off!(CTRL01_FREE, slide_dir));
                                let __v = 0i16;
                                m.w_i16(__a, __v);
                            }
                            {
                                let __a = ({
                                    let __a = (m
                                        .r_u32(pCf2.wrapping_add(off!(CTRL02_FREE, pPlayer))))
                                    .wrapping_add(off!(classCTRL, mpFree));
                                    m.r_u32(__a)
                                })
                                .wrapping_add(off!(CTRL01_FREE, slide_timer));
                                let __v = (-16i8);
                                m.w_i8(__a, __v);
                            }
                            {
                                let __t73 = pCf.wrapping_add(off!(CTRL01_FREE, life_body));
                                {
                                    let __a = __t73;
                                    let __v = ((m.r_i16(__t73) as i32).wrapping_sub(
                                        ((shock_value.wrapping_mul(2i32) as i16) as i32),
                                    ) as i16);
                                    m.w_i16(__a, __v);
                                }
                            }
                            if ((m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, life_body))) as i32)
                                > 0i32)
                            {
                                {
                                    let __t74 =
                                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                    {
                                        let __a = __t74;
                                        let __v = (m.r_f32(__t74) * Ps2F32::from_bits(0x3f666666)/* 0.9 */);
                                        m.w_f32(__a, __v);
                                    }
                                }
                                m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_group)), 255u8);
                                m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_timer)), 0u8);
                            }
                            {
                                let __a = 0x4b1d64u32;
                                let __v = (m.r_i32(0x4b1d64u32) | 1i32);
                                m.w_i32(__a, __v);
                            }
                        }
                    } else {
                        if ((if (dir_y0 < 0i32) {
                            dir_y0.wrapping_neg()
                        } else {
                            dir_y0
                        }) < 0x100i32)
                        {
                            {
                                let __t75 = pCf.wrapping_add(off!(CTRL01_FREE, life_body));
                                {
                                    let __a = __t75;
                                    let __v = ((m.r_i16(__t75) as i32).wrapping_sub(
                                        ((rt::div_s32(
                                            {
                                                let __a = 0x45b100u32.wrapping_add(
                                                    (m.r_i8(pCf.wrapping_add(off!(
                                                        CTRL01_FREE,
                                                        chariot_kind
                                                    )))
                                                        as u32)
                                                        .wrapping_mul(4),
                                                );
                                                m.r_i32(__a)
                                            },
                                            8i32,
                                        ) as i16) as i32),
                                    ) as i16);
                                    m.w_i16(__a, __v);
                                }
                            }
                        } else {
                            if ((if (dir_y0 < 0i32) {
                                dir_y0.wrapping_neg()
                            } else {
                                dir_y0
                            }) < 0x200i32)
                            {
                                {
                                    let __t76 = pCf.wrapping_add(off!(CTRL01_FREE, life_body));
                                    {
                                        let __a = __t76;
                                        let __v = ((m.r_i16(__t76) as i32).wrapping_sub(
                                            ((rt::div_s32(
                                                {
                                                    let __a = 0x45b100u32.wrapping_add(
                                                        (m.r_i8(pCf.wrapping_add(off!(
                                                            CTRL01_FREE,
                                                            chariot_kind
                                                        )))
                                                            as u32)
                                                            .wrapping_mul(4),
                                                    );
                                                    m.r_i32(__a)
                                                },
                                                16i32,
                                            ) as i16)
                                                as i32),
                                        )
                                            as i16);
                                        m.w_i16(__a, __v);
                                    }
                                }
                            }
                        }
                    }
                }
                if (((((({
                    let __a = pOm.wrapping_add(off!(classWORK_CORE, mId));
                    m.r_u8(__a)
                } as i32)
                    != 37i32)
                    && !((m.r_i32(0x552548u32) & 8i32) != 0))
                    && !(m.r_u8(pCf2.wrapping_add(off!(CTRL02_FREE, race_abort_flg))) != 0))
                    && (({
                        let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                            .wrapping_add(off!(classCHARACTER, mLife));
                        m.r_i16(__a)
                    } as i32)
                        >= 0i32))
                    && ((m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, life_body))) as i32) <= 0i32))
                {
                    if (!(m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_group))) != 0)
                        && !(m.r_i32(0x4b1d0cu32) != 0))
                    {
                        {
                            let __a = 0x4b1d64u32;
                            let __v = (m.r_i32(0x4b1d64u32) | 64i32);
                            m.w_i32(__a, __v);
                        }
                    }
                    {
                        let __t77: u32 = pCtrl;
                        {
                            let _ = m.call(0x29b490, &[rt::sx(__t77)], &[]);
                        }
                    };
                    {
                        let __t78: u32 = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pOm))))
                            .wrapping_add(off!(classOBJ_MODEL, mModel));
                        let __t79: i32 = 1i32;
                        let __t80: i32 = 21i32;
                        {
                            let _ = m.call(
                                0x14def0,
                                &[rt::sx(__t78), __t79 as i64 as u64, __t80 as i64 as u64],
                                &[],
                            );
                        }
                    };
                    m.w_u8(pCtrl.wrapping_add(off!(classWORK_CORE, mRno1)), 2u8);
                    if (m.r_i32(0x4b1d0cu32) != 0) {
                        {
                            let __t81: u32 = 0x4bc400u32;
                            let __t82: i32 = 0i32;
                            let __t83: u16 = 10u16;
                            {
                                let _ = m.call(
                                    0x12d000,
                                    &[rt::sx(__t81), __t82 as i64 as u64, __t83 as u64],
                                    &[],
                                );
                            }
                        };
                        {
                            let __t84: u32 = 0x4bc400u32;
                            let __t85: i32 = 0i32;
                            let __t86: u8 = 90u8;
                            let __t87: u8 = 50u8;
                            let __t88: u16 = 20u16;
                            {
                                let _ = m.call(
                                    0x12d070,
                                    &[
                                        rt::sx(__t84),
                                        __t85 as i64 as u64,
                                        __t86 as u64,
                                        __t87 as u64,
                                        __t88 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        m.w_u8(pCf2.wrapping_add(off!(CTRL02_FREE, race_abort_flg)), 1u8);
                        {
                            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                .wrapping_add(off!(classCHARACTER, mMuteki_flag));
                            let __v = (-1i8);
                            m.w_i8(__a, __v);
                        }
                    } else {
                        {
                            let __t89: u32 = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar)));
                            let __t90: i32 = 15i32;
                            let __t91: i32 = 0i32;
                            {
                                let _ = m.call(
                                    0x24a400,
                                    &[rt::sx(__t89), __t90 as i64 as u64, __t91 as i64 as u64],
                                    &[],
                                );
                            }
                        };
                        {
                            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                .wrapping_add(off!(classCHARACTER, mLife));
                            let __v = (-1i16);
                            m.w_i16(__a, __v);
                        }
                    }
                    if {
                        let __t92: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                        ctrl01_move_main_29c150__se_area_check(m, __t92)
                    } {
                        {
                            let __t93: u32 = 0x90a0b00u32;
                            let __t94: u32 = 0u32;
                            let __t95: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t96: u32 = 0u32;
                            let __t97: i8 = 0i8;
                            let __t98: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t93),
                                        rt::sx(__t94),
                                        rt::sx(__t95),
                                        rt::sx(__t96),
                                        __t97 as i64 as u64,
                                        __t98 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    m.leave(fp);
                    return;
                }
            }
            if ((if (dir_y0 < 0i32) {
                dir_y0.wrapping_neg()
            } else {
                dir_y0
            }) < 0x400i32)
            {
                {
                    let __t99 = (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */);
                    {
                        let __a = __t99;
                        let __v =
                            ((m.r_i16(__t99) as i32).wrapping_add(
                                ((rt::div_s32(
                                    dir_y0.wrapping_mul(
                                        (m.r_f32(
                                            pCtrl.wrapping_add(
                                                0x248, /* classOBJ_MODEL::mSpd_z */
                                            ),
                                        )
                                        .to_i32() as i32)
                                            .wrapping_add(2i32),
                                    ),
                                    0x800i32,
                                ) as i16) as i32),
                            ) as i16);
                        m.w_i16(__a, __v);
                    }
                }
            }
            if ((m.r_i32(0x4b1d0cu32) != 0)
                && (Ps2F32::from_bits(0x00000000)/* 0.0 */)
                    .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))))
            {
                if (Ps2F32::from_bits(0x41000000)/* 8.0 */)
                    .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                {
                    {
                        let __t100: u32 = 0x4bc400u32;
                        let __t101: i32 = 0i32;
                        let __t102: u16 = 10u16;
                        {
                            let _ = m.call(
                                0x12d000,
                                &[rt::sx(__t100), __t101 as i64 as u64, __t102 as u64],
                                &[],
                            );
                        }
                    };
                    {
                        let __t103: u32 = 0x4bc400u32;
                        let __t104: i32 = 0i32;
                        let __t105: u8 = 0u8;
                        let __t106: u8 = 0u8;
                        let __t107: u16 = 1u16;
                        {
                            let _ = m.call(
                                0x12d070,
                                &[
                                    rt::sx(__t103),
                                    __t104 as i64 as u64,
                                    __t105 as u64,
                                    __t106 as u64,
                                    __t107 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                } else {
                    {
                        let __t108: u32 = 0x4bc400u32;
                        let __t109: i32 = 0i32;
                        let __t110: u16 = 6u16;
                        {
                            let _ = m.call(
                                0x12d000,
                                &[rt::sx(__t108), __t109 as i64 as u64, __t110 as u64],
                                &[],
                            );
                        }
                    };
                    {
                        let __t111: u32 = 0x4bc400u32;
                        let __t112: i32 = 0i32;
                        let __t113: u8 = 0u8;
                        let __t114: u8 = 0u8;
                        let __t115: u16 = 1u16;
                        {
                            let _ = m.call(
                                0x12d070,
                                &[
                                    rt::sx(__t111),
                                    __t112 as i64 as u64,
                                    __t113 as u64,
                                    __t114 as u64,
                                    __t115 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
            }
            if {
                let __t116: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                ctrl01_move_main_29c150__se_area_check(m, __t116)
            } {
                {
                    let __t117: u32 = 0xd0a0b00u32;
                    let __t118: u32 = 0u32;
                    let __t119: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    let __t120: u32 = 0u32;
                    let __t121: i8 = 0i8;
                    let __t122: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t117),
                                rt::sx(__t118),
                                rt::sx(__t119),
                                rt::sx(__t120),
                                __t121 as i64 as u64,
                                __t122 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
        }
        {
            let __a = (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
            let __v = {
                let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                m.r_u32(__a)
            };
            m.w_u32(__a, __v);
        }
        {
            let __a = (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x48 /* classMODEL_BASE::mPos_z */);
            let __v = {
                let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x48 /* classMODEL_BASE::mPos_z */);
                m.r_u32(__a)
            };
            m.w_u32(__a, __v);
        }
    }
    if (m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, o_vs_s_muteki_timer))) != 0) {
        {
            let __t123 = pCf.wrapping_add(off!(CTRL01_FREE, o_vs_s_muteki_timer));
            {
                let __a = __t123;
                let __v = ((m.r_u8(__t123) as i32).wrapping_sub(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
    }
    if (((({
        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mAdj_obj)))
            .wrapping_add(off!(classADJ_OBJ, mAdj_flag));
        m.r_u16(__a)
    } as i32)
        | ({
            let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mAdj_obj)))
                .wrapping_add(off!(classADJ_OBJ, mAdj_flag_old));
            m.r_u16(__a)
        } as i32))
        & 8i32)
        != 0)
    {
        pTarget_om_2 = {
            let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mAdj_obj)))
                .wrapping_add(off!(classADJ_OBJ, mpOm_adr));
            m.r_u32(__a)
        };
        if (pTarget_om_2 != 0) {
            if ((((m.r_u8(pTarget_om_2.wrapping_add(off!(classWORK_CORE, mId))) as i32) == 67i32)
                || ((m.r_u8(pTarget_om_2.wrapping_add(off!(classWORK_CORE, mId))) as i32)
                    == 11i32))
                || ((m.r_u8(pTarget_om_2.wrapping_add(off!(classWORK_CORE, mId))) as i32) == 37i32))
            {
                pTc_2 = {
                    let __a = (m.r_u32(pTarget_om_2.wrapping_add(off!(classOM, mpFree))))
                        .wrapping_add(off!(OM0A_FREE, pParent));
                    m.r_u32(__a)
                };
                if (pTc_2 != 0) {
                    pTf_2 = m.r_u32(pTc_2.wrapping_add(off!(classCTRL, mpFree)));
                    m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_timer)), 60u8);
                    {
                        let __a = pTf_2.wrapping_add(off!(CTRL01_FREE, push_group));
                        let __v = {
                            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                .wrapping_add(off!(classWORK_CORE, mGroup));
                            m.r_u8(__a)
                        };
                        m.w_u8(__a, __v);
                    }
                    if (Ps2F32::from_bits(0x3f800000)/* 1.0 */).ps2_lt(
                        (if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x))))
                            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                        {
                            (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)))))
                        } else {
                            m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)))
                        }),
                    ) {
                        if (if (m.r_f32(pTf_2.wrapping_add(off!(CTRL01_FREE, slide_spd_xx))))
                            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                        {
                            (-(m.r_f32(pTf_2.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))))
                        } else {
                            m.r_f32(pTf_2.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))
                        })
                        .ps2_lt(Ps2F32::from_bits(0x3f800000) /* 1.0 */)
                        {
                            {
                                let __t124 = pTf_2.wrapping_add(off!(CTRL01_FREE, slide_spd_xx));
                                {
                                    let __a = __t124;
                                    let __v = (m.r_f32(__t124)
                                        + (m.r_f32(
                                            pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)),
                                        ) * {
                                            let __a =
                                                0x45b110u32.wrapping_add(
                                                    (m.r_i8(pCf.wrapping_add(off!(
                                                        CTRL01_FREE,
                                                        chariot_kind
                                                    )))
                                                        as u32)
                                                        .wrapping_mul(4),
                                                );
                                            m.r_f32(__a)
                                        }));
                                    m.w_f32(__a, __v);
                                }
                            }
                            m.w_f32(
                                pTf_2.wrapping_add(off!(CTRL01_FREE, slide_spd_x)),
                                Ps2F32::from_bits(0x00000000), /* 0.0 */
                            );
                            m.w_i16(pTf_2.wrapping_add(off!(CTRL01_FREE, slide_dir)), 0i16);
                            m.w_i8(pTf_2.wrapping_add(off!(CTRL01_FREE, slide_timer)), (-16i8));
                            m.w_u8(pTf_2.wrapping_add(off!(CTRL01_FREE, attacked_timer)), 30u8);
                            {
                                let __t125 =
                                    pTc_2.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                {
                                    let __a = __t125;
                                    let __v =
                                        (m.r_f32(__t125) * Ps2F32::from_bits(0x3f4ccccd)/* 0.8 */);
                                    m.w_f32(__a, __v);
                                }
                            }
                            if (((m.r_u8(pTarget_om_2.wrapping_add(off!(classWORK_CORE, mId)))
                                as i32)
                                != 37i32)
                                && ((m.r_i16(pTarget_om_2.wrapping_add(off!(classCHARACTER, mLife)))
                                    as i32)
                                    >= 0i32))
                            {
                                let _ = {
                                    let __t126: u32 =
                                        m.r_u32(pTf_2.wrapping_add(off!(CTRL01_FREE, pChar)));
                                    let __t127: i32 = 0i32;
                                    (m.call(0x2b2c30, &[rt::sx(__t126), __t127 as i64 as u64], &[])
                                        .0 as i32)
                                };
                            }
                            {
                                let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                    .wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                                let __v = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                m.w_f32(__a, __v);
                            }
                            m.w_f32(
                                pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)),
                                Ps2F32::from_bits(0x00000000), /* 0.0 */
                            );
                            {
                                let __t128 = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                                {
                                    let __a = __t128;
                                    let __v =
                                        (m.r_f32(__t128) * Ps2F32::from_bits(0xbf000000)/* -0.5 */);
                                    m.w_f32(__a, __v);
                                }
                            }
                            {
                                let __a = pCf.wrapping_add(off!(CTRL01_FREE, slide_dir));
                                let __v = ((m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, slide_dir)))
                                    as i32)
                                    .wrapping_neg()
                                    as i16);
                                m.w_i16(__a, __v);
                            }
                            let _ = {
                                let __t129: u32 = 0x4fe920u32;
                                let __t130: i32 = (-1i32);
                                let __t131: i32 = 0i32;
                                let __t132: i32 = (-1i32);
                                let __t133: u8 = 64u8;
                                (m.call(
                                    0x1fc6a0,
                                    &[
                                        rt::sx(__t129),
                                        __t130 as i64 as u64,
                                        __t131 as i64 as u64,
                                        __t132 as i64 as u64,
                                        __t133 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                        }
                    } else {
                        if (if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx))))
                            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                        {
                            (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))))
                        } else {
                            m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))
                        })
                        .ps2_lt(Ps2F32::from_bits(0x3f800000) /* 1.0 */)
                        {
                            {
                                let __t134: u32 = (fp + 0x60);
                                let __t135: u32 = (pCtrl
                                    .wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                                let __t136: u32 = (pTarget_om_2
                                    .wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                                {
                                    let _ = m.call(
                                        0x103238,
                                        &[rt::sx(__t134), rt::sx(__t135), rt::sx(__t136)],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __a = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx));
                                let __v = (m.r_f32((fp + 0x60)) / Ps2F32::from_bits(0x42480000)/* 50.0 */);
                                m.w_f32(__a, __v);
                            }
                            m.w_f32(
                                pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)),
                                Ps2F32::from_bits(0x00000000), /* 0.0 */
                            );
                            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, attacked_timer)), 6u8);
                            m.w_i16(pCf.wrapping_add(off!(CTRL01_FREE, slide_dir)), 0i16);
                            m.w_i8(pCf.wrapping_add(off!(CTRL01_FREE, slide_timer)), (-16i8));
                            if {
                                let __t137: u32 = (pChar
                                    .wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                                ctrl01_move_main_29c150__se_area_check(m, __t137)
                            } {
                                {
                                    let __t138: u32 = 0x80a0b00u32;
                                    let __t139: u32 = 0u32;
                                    let __t140: u32 = (pChar
                                        .wrapping_add(off!(classOBJ_MODEL, mModel)))
                                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                                    let __t141: u32 = 0u32;
                                    let __t142: i8 = 0i8;
                                    let __t143: u8 = 0u8;
                                    {
                                        let _ = m.call(
                                            0x22ba60,
                                            &[
                                                rt::sx(__t138),
                                                rt::sx(__t139),
                                                rt::sx(__t140),
                                                rt::sx(__t141),
                                                __t142 as i64 as u64,
                                                __t143 as u64,
                                            ],
                                            &[],
                                        );
                                    }
                                };
                            }
                        }
                    }
                }
            }
            if ((m.r_u8(pTarget_om_2.wrapping_add(off!(classWORK_CORE, mId))) as i32) == 60i32) {
                {
                    let __t144 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                    {
                        let __a = __t144;
                        let __v = (m.r_f32(__t144) * Ps2F32::from_bits(0x3f19999a)/* 0.6 */);
                        m.w_f32(__a, __v);
                    }
                }
            }
        }
    } else {
        if ((m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_timer))) as i32) > 0i32) {
            {
                let __t145 = pCf.wrapping_add(off!(CTRL01_FREE, push_timer));
                {
                    let __a = __t145;
                    let __v = ((m.r_u8(__t145) as i32).wrapping_sub(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
        } else {
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, push_group)), 255u8);
        }
    }
    {
        let __a = pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z));
        let __v = ({
            let __a = 0x45b0c0u32.wrapping_add(
                (m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, chariot_kind))) as u32).wrapping_mul(4),
            );
            m.r_f32(__a)
        } * {
            let __a = (0x45af70u32.wrapping_add(
                (m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, chariot_kind))) as u32)
                    .wrapping_mul(0x20),
            ))
            .wrapping_add(
                (m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, level))) as u32).wrapping_mul(4),
            );
            m.r_f32(__a)
        });
        m.w_f32(__a, __v);
    }
    if (Ps2F32::from_bits(0x00000000)/* 0.0 */)
        .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
    {
        if ((m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, foot_sound_cnt))) as i32) <= 0i32) {
            d0 = (m
                .r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))
                .to_i32() as i32);
            if (d0 > 30i32) {
                d0 = 30i32;
            }
            m.w_u8(
                pCf.wrapping_add(off!(CTRL01_FREE, foot_sound_cnt)),
                (55i32.wrapping_sub(d0) as u8),
            );
            if (m.r_i32(0x4b1d0cu32) != 0) {
                {
                    let __t146: u32 = 0x40a0b00u32;
                    let __t147: u32 = 0u32;
                    let __t148: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    let __t149: u32 = 0u32;
                    let __t150: i8 = 0i8;
                    let __t151: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t146),
                                rt::sx(__t147),
                                rt::sx(__t148),
                                rt::sx(__t149),
                                __t150 as i64 as u64,
                                __t151 as u64,
                            ],
                            &[],
                        );
                    }
                };
            } else {
                {
                    let __t152: u32 = 0xf0a0b00u32;
                    let __t153: u32 = 0u32;
                    let __t154: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    let __t155: u32 = 0u32;
                    let __t156: i8 = 0i8;
                    let __t157: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t152),
                                rt::sx(__t153),
                                rt::sx(__t154),
                                rt::sx(__t155),
                                __t156 as i64 as u64,
                                __t157 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
        }
        {
            let __t158 = pCf.wrapping_add(off!(CTRL01_FREE, foot_sound_cnt));
            {
                let __a = __t158;
                let __v = ((m.r_u8(__t158) as i32).wrapping_sub(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        if !(m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_cnt))) != 0) {
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_cnt)), 15u8);
            if {
                let __t159: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                ctrl01_move_main_29c150__se_area_check(m, __t159)
            } {
                if (m.r_i32(0x4b1d0cu32) != 0) {
                    if (m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_tgl))) != 0) {
                        {
                            let __t160: u32 = 0xa0a0b00u32;
                            let __t161: u32 = 0u32;
                            let __t162: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t163: u32 = 0u32;
                            let __t164: i8 = 0i8;
                            let __t165: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t160),
                                        rt::sx(__t161),
                                        rt::sx(__t162),
                                        rt::sx(__t163),
                                        __t164 as i64 as u64,
                                        __t165 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    } else {
                        {
                            let __t166: u32 = 0xb0a0b00u32;
                            let __t167: u32 = 0u32;
                            let __t168: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t169: u32 = 0u32;
                            let __t170: i8 = 0i8;
                            let __t171: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t166),
                                        rt::sx(__t167),
                                        rt::sx(__t168),
                                        rt::sx(__t169),
                                        __t170 as i64 as u64,
                                        __t171 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                } else {
                    if (m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_tgl))) != 0) {
                        {
                            let __t172: u32 = 0x100a0b00u32;
                            let __t173: u32 = 0u32;
                            let __t174: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t175: u32 = 0u32;
                            let __t176: i8 = 0i8;
                            let __t177: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t172),
                                        rt::sx(__t173),
                                        rt::sx(__t174),
                                        rt::sx(__t175),
                                        __t176 as i64 as u64,
                                        __t177 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    } else {
                        {
                            let __t178: u32 = 0x110a0b00u32;
                            let __t179: u32 = 0u32;
                            let __t180: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t181: u32 = 0u32;
                            let __t182: i8 = 0i8;
                            let __t183: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t178),
                                        rt::sx(__t179),
                                        rt::sx(__t180),
                                        rt::sx(__t181),
                                        __t182 as i64 as u64,
                                        __t183 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
            }
            {
                let __t184 = pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_tgl));
                {
                    let __a = __t184;
                    let __v = (((m.r_u8(__t184) as i32) ^ 1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
        }
        if (m.r_i32(0x4b1d0cu32) != 0) {
            {
                let __t185 = pCf.wrapping_add(off!(CTRL01_FREE, vib_body_cnt));
                {
                    let __a = __t185;
                    let __v = ((m.r_u8(__t185) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            if ((m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, vib_body_cnt))) as i32) > 32i32) {
                {
                    let __t186: u32 = 0x4bc400u32;
                    let __t187: i32 = 0i32;
                    let __t188: u16 = 1u16;
                    {
                        let _ = m.call(
                            0x12d000,
                            &[rt::sx(__t186), __t187 as i64 as u64, __t188 as u64],
                            &[],
                        );
                    }
                };
                {
                    let __t189: u32 = 0x4bc400u32;
                    let __t190: i32 = 0i32;
                    let __t191: u8 = 50u8;
                    let __t192: u8 = 70u8;
                    let __t193: u16 = 14u16;
                    {
                        let _ = m.call(
                            0x12d070,
                            &[
                                rt::sx(__t189),
                                __t190 as i64 as u64,
                                __t191 as u64,
                                __t192 as u64,
                                __t193 as u64,
                            ],
                            &[],
                        );
                    }
                };
                m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, vib_body_cnt)), 0u8);
            }
        } else {
            if !(m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_cnt))) != 0) {
                m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_cnt)), 12u8);
            }
        }
        {
            let __t194 = pCf.wrapping_add(off!(CTRL01_FREE, wheel_sound_cnt));
            {
                let __a = __t194;
                let __v = ((m.r_u8(__t194) as i32).wrapping_sub(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
    }
    if (({
        pHit = {
            let __t195: u32 = pOm.wrapping_add(off!(classCHARACTER, mHit));
            let __t196: i32 = 0i32;
            (m.call(0x173230, &[rt::sx(__t195), __t196 as i64 as u64], &[])
                .0 as u32)
        };
        let __t197: u32 = pHit;
        __t197
    } != 0)
        && ((m.r_u64(pHit.wrapping_add(off!(HIT_WORK, damage_attr))) & 0x8000000000000000u64) != 0))
    {
        if (m.r_u8(0x4ea14au32) != 0) {
            if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) <= 0i32) {
                {
                    let __t198: u32 = (fp + 0x70);
                    let __t199: u32 = (({
                        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(off!(classMODEL_BASE, mpWmat));
                        m.r_u32(__a)
                    })
                    .wrapping_add(0x100))
                    .wrapping_add(0x30);
                    ctrl01_move_main_29c150__scevu0copyvector(m, __t198, __t199)
                };
            } else {
                {
                    let __t200: u32 = (fp + 0x70);
                    let __t201: u32 = (({
                        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(off!(classMODEL_BASE, mpWmat));
                        m.r_u32(__a)
                    })
                    .wrapping_add(0x100))
                    .wrapping_add(0x30);
                    ctrl01_move_main_29c150__scevu0copyvector(m, __t200, __t201)
                };
                {
                    let __t202 = (fp + 0x70).wrapping_add(4);
                    {
                        let __a = __t202;
                        let __v = (m.r_f32(__t202) + Ps2F32::from_bits(0x42280000)/* 42.0 */);
                        m.w_f32(__a, __v);
                    }
                }
                {
                    let __t203: u32 = (fp + 0x70);
                    let __t204: i32 = ({
                        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */);
                        m.r_i16(__a)
                    } as i32);
                    ctrl01_move_main_29c150__add_wheel_ofs(m, __t203, __t204)
                };
            }
            if (Ps2F32::from_bits(0x3f800000)/* 1.0 */)
                .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
            {
                {
                    let __t205: u32 = (fp + 0x70);
                    let __t206: i16 = ((m.r_i16(
                        (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */),
                    ) as i32)
                        .wrapping_add(0x800i32) as i16);
                    {
                        let _ = m.call(0x1cdb50, &[rt::sx(__t205), __t206 as i64 as u64], &[]);
                    }
                };
            }
        }
        if (({
            let __a = pOm.wrapping_add(off!(classWORK_CORE, mId));
            m.r_u8(__a)
        } as i32)
            == 67i32)
        {
            damage_rate = ({
                let __a = 0x45b130u32.wrapping_add((m.r_u8(0x4be304u32) as u32).wrapping_mul(4));
                m.r_f32(__a)
            } / Ps2F32::from_bits(0x40000000)/* 2.0 */);
        } else {
            damage_rate = Ps2F32::from_bits(0x3e000000) /* 0.125 */;
            if (({
                let __a = (m.r_u32(pHit.wrapping_add(off!(HIT_WORK, pDamage_work))))
                    .wrapping_add(off!(classWORK_CORE, mId));
                m.r_u8(__a)
            } as i32)
                == 67i32)
            {
                damage_rate = Ps2F32::from_bits(0x3e800000) /* 0.25 */;
            }
            if (({
                let __a = (m.r_u32(pHit.wrapping_add(off!(HIT_WORK, pDamage_work))))
                    .wrapping_add(off!(classWORK_CORE, mId));
                m.r_u8(__a)
            } as i32)
                == 37i32)
            {
                damage_rate = Ps2F32::from_bits(0x3e800000) /* 0.25 */;
            }
        }
        if (({
            let __a = pOm.wrapping_add(off!(classWORK_CORE, mId));
            m.r_u8(__a)
        } as i32)
            != 37i32)
        {
            if (!(m.r_i32(0x4b1d0cu32) != 0) || !((m.r_i32(0x4be564u32) & 0x800i32) != 0)) {
                if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) > 0i32) {
                    if ({
                        {
                            let __t207 = pCf.wrapping_add(off!(CTRL01_FREE, life_r));
                            {
                                let __a = __t207;
                                let __v = (m.r_i32(__t207)).wrapping_sub(
                                    ((m.r_f32(
                                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                                    ) * damage_rate)
                                        .to_i32() as i32),
                                );
                                m.w_i32(__a, __v);
                            }
                        }
                        let __t208: i32 = m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r)));
                        __t208
                    } < 0i32)
                    {
                        m.w_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r)), 0i32);
                        wheel_break_flg = 1u32;
                    }
                }
            }
        } else {
            if ({
                {
                    let __t209 = pCf.wrapping_add(off!(CTRL01_FREE, life_r));
                    {
                        let __a = __t209;
                        let __v = (m.r_i32(__t209)).wrapping_sub(rt::div_s32(
                            ((m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))
                                * damage_rate)
                                .to_i32() as i32),
                            2i32,
                        ));
                        m.w_i32(__a, __v);
                    }
                }
                let __t210: i32 = m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r)));
                __t210
            } < rt::div_s32(m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_max))), 2i32))
            {
                {
                    let __a = pCf.wrapping_add(off!(CTRL01_FREE, life_r));
                    let __v =
                        rt::div_s32(m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_max))), 2i32);
                    m.w_i32(__a, __v);
                }
            }
        }
        if (m.r_u8(0x4ea14au32) != 0) {
            if {
                let __t211: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                ctrl01_move_main_29c150__se_area_check(m, __t211)
            } {
                {
                    let __t212: u32 = 0x50a0b00u32;
                    let __t213: u32 = 0u32;
                    let __t214: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    let __t215: u32 = 0u32;
                    let __t216: i8 = 0i8;
                    let __t217: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t212),
                                rt::sx(__t213),
                                rt::sx(__t214),
                                rt::sx(__t215),
                                __t216 as i64 as u64,
                                __t217 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
        }
    }
    if (({
        pHit = {
            let __t218: u32 = pOm.wrapping_add(off!(classCHARACTER, mHit));
            let __t219: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t218), __t219 as i64 as u64], &[])
                .0 as u32)
        };
        let __t220: u32 = pHit;
        __t220
    } != 0)
        && ((m.r_u64(pHit.wrapping_add(off!(HIT_WORK, damage_attr))) & 0x8000000000000000u64) != 0))
    {
        if (m.r_u8(0x4ea14au32) != 0) {
            if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) <= 0i32) {
                {
                    let __t221: u32 = (fp + 0x80);
                    let __t222: u32 = (({
                        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(off!(classMODEL_BASE, mpWmat));
                        m.r_u32(__a)
                    })
                    .wrapping_add(0x140))
                    .wrapping_add(0x30);
                    ctrl01_move_main_29c150__scevu0copyvector(m, __t221, __t222)
                };
            } else {
                {
                    let __t223: u32 = (fp + 0x80);
                    let __t224: u32 = (({
                        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(off!(classMODEL_BASE, mpWmat));
                        m.r_u32(__a)
                    })
                    .wrapping_add(0x140))
                    .wrapping_add(0x30);
                    ctrl01_move_main_29c150__scevu0copyvector(m, __t223, __t224)
                };
                {
                    let __t225 = (fp + 0x80).wrapping_add(4);
                    {
                        let __a = __t225;
                        let __v = (m.r_f32(__t225) + Ps2F32::from_bits(0x42280000)/* 42.0 */);
                        m.w_f32(__a, __v);
                    }
                }
                {
                    let __t226: u32 = (fp + 0x80);
                    let __t227: i32 = ({
                        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */);
                        m.r_i16(__a)
                    } as i32);
                    ctrl01_move_main_29c150__add_wheel_ofs(m, __t226, __t227)
                };
            }
            if (Ps2F32::from_bits(0x3f800000)/* 1.0 */)
                .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
            {
                {
                    let __t228: u32 = (fp + 0x80);
                    let __t229: i16 = ((m.r_i16(
                        (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */),
                    ) as i32)
                        .wrapping_add(0x800i32) as i16);
                    {
                        let _ = m.call(0x1cdb50, &[rt::sx(__t228), __t229 as i64 as u64], &[]);
                    }
                };
            }
        }
        if (({
            let __a = pOm.wrapping_add(off!(classWORK_CORE, mId));
            m.r_u8(__a)
        } as i32)
            == 67i32)
        {
            damage_rate_2 = ({
                let __a = 0x45b130u32.wrapping_add((m.r_u8(0x4be304u32) as u32).wrapping_mul(4));
                m.r_f32(__a)
            } / Ps2F32::from_bits(0x40000000)/* 2.0 */);
        } else {
            damage_rate_2 = Ps2F32::from_bits(0x3e000000) /* 0.125 */;
            if (({
                let __a = (m.r_u32(pHit.wrapping_add(off!(HIT_WORK, pDamage_work))))
                    .wrapping_add(off!(classWORK_CORE, mId));
                m.r_u8(__a)
            } as i32)
                == 67i32)
            {
                damage_rate_2 = Ps2F32::from_bits(0x3e800000) /* 0.25 */;
            }
            if (({
                let __a = (m.r_u32(pHit.wrapping_add(off!(HIT_WORK, pDamage_work))))
                    .wrapping_add(off!(classWORK_CORE, mId));
                m.r_u8(__a)
            } as i32)
                == 37i32)
            {
                damage_rate_2 = Ps2F32::from_bits(0x3e800000) /* 0.25 */;
            }
        }
        if (({
            let __a = pOm.wrapping_add(off!(classWORK_CORE, mId));
            m.r_u8(__a)
        } as i32)
            != 37i32)
        {
            if (!(m.r_i32(0x4b1d0cu32) != 0) || !((m.r_i32(0x4be564u32) & 0x800i32) != 0)) {
                if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) > 0i32) {
                    if ({
                        {
                            let __t230 = pCf.wrapping_add(off!(CTRL01_FREE, life_l));
                            {
                                let __a = __t230;
                                let __v = (m.r_i32(__t230)).wrapping_sub(
                                    ((m.r_f32(
                                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                                    ) * damage_rate_2)
                                        .to_i32() as i32),
                                );
                                m.w_i32(__a, __v);
                            }
                        }
                        let __t231: i32 = m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l)));
                        __t231
                    } < 0i32)
                    {
                        m.w_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l)), 0i32);
                        wheel_break_flg = 1u32;
                    }
                }
            }
        } else {
            if ({
                {
                    let __t232 = pCf.wrapping_add(off!(CTRL01_FREE, life_l));
                    {
                        let __a = __t232;
                        let __v = (m.r_i32(__t232)).wrapping_sub(rt::div_s32(
                            ((m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))
                                * damage_rate_2)
                                .to_i32() as i32),
                            2i32,
                        ));
                        m.w_i32(__a, __v);
                    }
                }
                let __t233: i32 = m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l)));
                __t233
            } < rt::div_s32(m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_max))), 2i32))
            {
                {
                    let __a = pCf.wrapping_add(off!(CTRL01_FREE, life_l));
                    let __v =
                        rt::div_s32(m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_max))), 2i32);
                    m.w_i32(__a, __v);
                }
            }
        }
        if !(m.r_u8(0x4ea14au32) != 0) {
            if {
                let __t234: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                ctrl01_move_main_29c150__se_area_check(m, __t234)
            } {
                {
                    let __t235: u32 = 0x50a0b00u32;
                    let __t236: u32 = 0u32;
                    let __t237: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    let __t238: u32 = 0u32;
                    let __t239: i8 = 0i8;
                    let __t240: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t235),
                                rt::sx(__t236),
                                rt::sx(__t237),
                                rt::sx(__t238),
                                __t239 as i64 as u64,
                                __t240 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
        }
    }
    if ((m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) == 0i32)
        || (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) == 0i32))
    {
        {
            let __t241 = pCf.wrapping_add(off!(CTRL01_FREE, wheel_break_sound));
            {
                let __a = __t241;
                let __v = ((m.r_u8(__t241) as i32).wrapping_add(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        if ((m.r_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_break_sound))) as i32) > 30i32) {
            if {
                let __t242: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                ctrl01_move_main_29c150__se_area_check(m, __t242)
            } {
                {
                    let __t243: u32 = 0xd0a0b00u32;
                    let __t244: u32 = 0u32;
                    let __t245: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    let __t246: u32 = 0u32;
                    let __t247: i8 = 0i8;
                    let __t248: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t243),
                                rt::sx(__t244),
                                rt::sx(__t245),
                                rt::sx(__t246),
                                __t247 as i64 as u64,
                                __t248 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_break_sound)), 0u8);
        }
    }
    if (m.r_i32(0x4b1d0cu32) != 0) {
        if ({
            let __t249 = pCf.wrapping_add(off!(CTRL01_FREE, wheel_cure_timer));
            {
                let __a = __t249;
                let __v = ((m.r_u8(__t249) as i32).wrapping_sub(1i32) as u8);
                m.w_u8(__a, __v);
            }
            let __t250: u8 = m.r_u8(__t249);
            __t250
        } != 0)
        {
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, wheel_cure_timer)), 244u8);
            if ((m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r)))
                < rt::div_s32(m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_max))), 3i32))
                && (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) > 0i32))
            {
                {
                    let __t251 = pCf.wrapping_add(off!(CTRL01_FREE, life_r));
                    {
                        let __a = __t251;
                        let __v = (m.r_i32(__t251)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            if ((m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l)))
                < rt::div_s32(m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_max))), 3i32))
                && (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) > 0i32))
            {
                {
                    let __t252 = pCf.wrapping_add(off!(CTRL01_FREE, life_l));
                    {
                        let __a = __t252;
                        let __v = (m.r_i32(__t252)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
        }
    }
    {
        let __a = pCf.wrapping_add(off!(CTRL01_FREE, pNode));
        let __v = {
            let __t253: u32 = 0x545210u32;
            let __t254: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
            (m.call(0x2b0d00, &[rt::sx(__t253), rt::sx(__t254)], &[]).0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __a = pCf.wrapping_add(off!(CTRL01_FREE, route_dist));
        let __v = {
            let __t255: u32 = 0x545210u32;
            let __t256: u32 = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode)));
            let __t257: u32 = (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
            m.call(
                0x2b0bb0,
                &[rt::sx(__t255), rt::sx(__t256), rt::sx(__t257)],
                &[],
            )
            .1
        };
        m.w_f32(__a, __v);
    }
    m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, straight_flg)), 0u8);
    if (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))) != 0) {
        bet_dist = {
            let __t258: u32 = 0x545210u32;
            let __t259: u32 = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode)));
            let __t260: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
            m.call(
                0x2b0ae0,
                &[rt::sx(__t258), rt::sx(__t259), rt::sx(__t260)],
                &[],
            )
            .1
        };
        if ((({
            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))))
                .wrapping_add(off!(RACE_ROUTE_NODE, order_id));
            m.r_i16(__a)
        } as i32)
            == 0i32)
            && bet_dist.ps2_lt(Ps2F32::from_bits(0x466a6000) /* 15000.0 */))
        {
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, straight_flg)), 1u8);
        }
        if ((({
            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))))
                .wrapping_add(off!(RACE_ROUTE_NODE, order_id));
            m.r_i16(__a)
        } as i32)
            == 19i32)
            && (Ps2F32::from_bits(0x447a0000)/* 1000.0 */).ps2_lt(bet_dist))
        {
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, straight_flg)), 1u8);
        }
        if ((({
            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))))
                .wrapping_add(off!(RACE_ROUTE_NODE, order_id));
            m.r_i16(__a)
        } as i32)
            == 20i32)
            && bet_dist.ps2_lt(Ps2F32::from_bits(0x466a6000) /* 15000.0 */))
        {
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, straight_flg)), 1u8);
        }
        if ((({
            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))))
                .wrapping_add(off!(RACE_ROUTE_NODE, order_id));
            m.r_i16(__a)
        } as i32)
            == 39i32)
            && (Ps2F32::from_bits(0x447a0000)/* 1000.0 */).ps2_lt(bet_dist))
        {
            m.w_u8(pCf.wrapping_add(off!(CTRL01_FREE, straight_flg)), 1u8);
        }
    }
    {
        let __t261: u32 = pCtrl;
        {
            let _ = m.call(0x29bb70, &[rt::sx(__t261)], &[]);
        }
    };
    if ((pChar != 0) && ((m.r_i16(pCf2.wrapping_add(off!(CTRL02_FREE, wait_flg))) as i32) == 0i32))
    {
        speed_up_flg = 0u32;
        speed_down_flg = 0u32;
        if !((m.r_u64(pCtrl.wrapping_add(off!(classWORK_CORE, mCondition2))) & 2u64) != 0) {
            spd_id = 2i32;
            if (Ps2F32::from_bits(0x41a00000)/* 20.0 */)
                .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
            {
                spd_id = 0i32;
            } else {
                if (Ps2F32::from_bits(0x41200000)/* 10.0 */)
                    .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                {
                    spd_id = 1i32;
                }
            }
            spd_add = ({
                let __a = 0x45b0d0u32.wrapping_add(
                    (m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, chariot_kind))) as u32)
                        .wrapping_mul(4),
                );
                m.r_f32(__a)
            } * {
                let __a = (0x45af10u32.wrapping_add((spd_id as u32).wrapping_mul(0x20)))
                    .wrapping_add(
                        (m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, level))) as u32).wrapping_mul(4),
                    );
                m.r_f32(__a)
            });
            if ((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition))) & 8u64) != 0) {
                speed_down_flg = 1u32;
            }
            if ((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition))) & 4u64) != 0) {
                if (((m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) > 0i32)
                    && (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) > 0i32))
                    && (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina))) >= 0x1000i32))
                {
                    speed_up_flg = 1u32;
                }
                if ({
                    let __t262: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    let __t263: u32 = ((m.r_u32(pCf2.wrapping_add(off!(CTRL02_FREE, pPlayer))))
                        .wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    m.call(0x132bb0, &[rt::sx(__t262), rt::sx(__t263)], &[]).1
                })
                .ps2_lt(Ps2F32::from_bits(0x44bb8000) /* 1500.0 */)
                {
                    {
                        let __t264: u32 = 0x10a0b00u32;
                        let __t265: u32 = 0u32;
                        let __t266: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                        let __t267: u32 = 0u32;
                        let __t268: i8 = 0i8;
                        let __t269: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t264),
                                    rt::sx(__t265),
                                    rt::sx(__t266),
                                    rt::sx(__t267),
                                    __t268 as i64 as u64,
                                    __t269 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
            }
            if (speed_down_flg != 0) {
                if {
                    let __t270: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                        .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    ctrl01_move_main_29c150__se_area_check(m, __t270)
                } {
                    {
                        let __t271: u32 = 0x20a0b00u32;
                        let __t272: u32 = 0u32;
                        let __t273: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                        let __t274: u32 = 0u32;
                        let __t275: i8 = 0i8;
                        let __t276: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t271),
                                    rt::sx(__t272),
                                    rt::sx(__t273),
                                    rt::sx(__t274),
                                    __t275 as i64 as u64,
                                    __t276 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
            }
            if (speed_up_flg != 0) {
                spd = m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
                if spd.ps2_lt(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z)))) {
                    if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z))))
                        .ps2_lt((spd + spd_add))
                    {
                        m.w_f32(
                            pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                            (spd + (spd_add / Ps2F32::from_bits(0x41200000)/* 10.0 */)),
                        );
                        if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                            .ps2_lt(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z))))
                        {
                            {
                                let __a =
                                    pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                let __v = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z)));
                                m.w_u32(__a, __v);
                            }
                        }
                    } else {
                        m.w_f32(
                            pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                            (spd + spd_add),
                        );
                    }
                } else {
                    m.w_f32(
                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                        (spd + (spd_add / Ps2F32::from_bits(0x41200000)/* 10.0 */)),
                    );
                }
                {
                    let __t277 = pCf.wrapping_add(off!(CTRL01_FREE, stamina));
                    {
                        let __a = __t277;
                        let __v = (m.r_i32(__t277)).wrapping_sub(0x1000i32);
                        m.w_i32(__a, __v);
                    }
                }
                m.w_i16(pCf.wrapping_add(off!(CTRL01_FREE, spd_timer)), 30i16);
            } else {
                if (speed_down_flg != 0) {
                    {
                        let __t278 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                        {
                            let __a = __t278;
                            let __v = (m.r_f32(__t278)
                                - (Ps2F32::from_bits(0x3ecccccd) /* 0.4 */ * { let __a = 0x45b0d0u32.wrapping_add((m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, chariot_kind))) as u32).wrapping_mul(4)); m.r_f32(__a) }));
                            m.w_f32(__a, __v);
                        }
                    }
                    if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                        .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                    {
                        m.w_f32(
                            pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                            Ps2F32::from_bits(0x00000000), /* 0.0 */
                        );
                    }
                    m.w_i16(pCf.wrapping_add(off!(CTRL01_FREE, spd_timer)), 0i16);
                } else {
                    stamina_flag = (-1i32);
                    if ((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition))) & 2u64) != 0)
                    {
                        if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina))) < 0x1000i32) {
                            if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                                .ps2_lt(Ps2F32::from_bits(0x40a00000) /* 5.0 */)
                            {
                                stamina_flag = 3i32;
                            } else {
                                if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                                    .ps2_lt(Ps2F32::from_bits(0x41200000) /* 10.0 */)
                                {
                                    stamina_flag = 4i32;
                                }
                            }
                        }
                    } else {
                        if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z))))
                            .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                        {
                            if ({
                                {
                                    let __t279 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                    {
                                        let __a = __t279;
                                        let __v = (m.r_f32(__t279) - Ps2F32::from_bits(0x3e4ccccd) /* 0.2 */);
                                        m.w_f32(__a, __v);
                                    }
                                }
                                let __t280: Ps2F32 = m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
                                __t280
                            }).ps2_lt(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z)))) {
                                {
                                    let __a = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                    let __v = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z)));
                                    m.w_u32(__a, __v);
                                }
                            }
                        }
                        stamina_flag = (if (m
                            .r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                        .ps2_lt(Ps2F32::from_bits(0x41200000) /* 10.0 */)
                        {
                            0i32
                        } else {
                            (if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                                .ps2_lt(Ps2F32::from_bits(0x41a00000) /* 20.0 */)
                            {
                                1i32
                            } else {
                                2i32
                            })
                        });
                    }
                    if (stamina_flag >= 0i32) {
                        {
                            let __t281 = pCf.wrapping_add(off!(CTRL01_FREE, stamina));
                            {
                                let __a = __t281;
                                let __v = (m.r_i32(__t281)).wrapping_add(rt::div_s32(
                                    ({
                                        let __a = 0x4b0df0u32.wrapping_add(
                                            (m.r_i8(
                                                pCf.wrapping_add(off!(CTRL01_FREE, chariot_kind)),
                                            ) as u32)
                                                .wrapping_mul(2),
                                        );
                                        m.r_i16(__a)
                                    } as i32)
                                        .wrapping_mul(
                                            ({
                                                let __a = (0x45b070u32.wrapping_add(
                                                    (stamina_flag as u32).wrapping_mul(0x10),
                                                ))
                                                .wrapping_add(
                                                    (m.r_i8(
                                                        pCf.wrapping_add(off!(CTRL01_FREE, level)),
                                                    )
                                                        as u32)
                                                        .wrapping_mul(2),
                                                );
                                                m.r_i16(__a)
                                            } as i32),
                                        ),
                                    0x100i32,
                                ));
                                m.w_i32(__a, __v);
                            }
                        }
                        if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina)))
                            > m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina_max))))
                        {
                            {
                                let __a = pCf.wrapping_add(off!(CTRL01_FREE, stamina));
                                let __v = m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina_max)));
                                m.w_i32(__a, __v);
                            }
                        }
                    }
                    if (m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, spd_timer))) != 0) {
                        {
                            let __t282 = pCf.wrapping_add(off!(CTRL01_FREE, spd_timer));
                            {
                                let __a = __t282;
                                let __v = ((m.r_i16(__t282) as i32).wrapping_sub(1i32) as i16);
                                m.w_i16(__a, __v);
                            }
                        }
                    }
                }
            }
            if ((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition))) & 64u64) != 0) {
                spd_adj = (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))
                    / Ps2F32::from_bits(0x40a00000)/* 5.0 */);
                if spd_adj.ps2_lt(
                    (if ({
                        {
                            let __t283 = pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x));
                            {
                                let __a = __t283;
                                let __v = (m.r_f32(__t283) + {
                                    let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                        .wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                                    m.r_f32(__a)
                                });
                                m.w_f32(__a, __v);
                            }
                        }
                        let __t284: Ps2F32 =
                            m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)));
                        __t284
                    })
                    .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                    {
                        (-({
                            {
                                let __t285 = pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x));
                                {
                                    let __a = __t285;
                                    let __v = (m.r_f32(__t285) + {
                                        let __a = (m
                                            .r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                        .wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                                        m.r_f32(__a)
                                    });
                                    m.w_f32(__a, __v);
                                }
                            }
                            let __t286: Ps2F32 =
                                m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)));
                            __t286
                        }))
                    } else {
                        {
                            {
                                let __t287 = pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x));
                                {
                                    let __a = __t287;
                                    let __v = (m.r_f32(__t287) + {
                                        let __a = (m
                                            .r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                                        .wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                                        m.r_f32(__a)
                                    });
                                    m.w_f32(__a, __v);
                                }
                            }
                            let __t288: Ps2F32 =
                                m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)));
                            __t288
                        }
                    }),
                ) {
                    if (Ps2F32::from_bits(0x00000000)/* 0.0 */)
                        .ps2_lt(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))
                    {
                        m.w_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)), spd_adj);
                    } else {
                        m.w_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)), (-spd_adj));
                    }
                }
            } else {
                if (!((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition))) & 2u64) != 0)
                    || ((m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina))) < 0x1000i32)
                        && (Ps2F32::from_bits(0x41200000)/* 10.0 */).ps2_lt(
                            m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)),
                        )))
                {
                    if ((m.r_i8(pCf2.wrapping_add(off!(CTRL02_FREE, race_no))) as i32) != 5i32) {
                        if ((Ps2F32::from_bits(0x40800000)/* 4.0 */).ps2_lt(
                            m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)),
                        ) && !(m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, spd_timer))) != 0))
                        {
                            {
                                let __t289 =
                                    pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                {
                                    let __a = __t289;
                                    let __v = (m.r_f32(__t289) - Ps2F32::from_bits(0x3c03126f)/* 0.008 */);
                                    m.w_f32(__a, __v);
                                }
                            }
                            if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                                .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                            {
                                m.w_f32(
                                    pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                                    Ps2F32::from_bits(0x00000000), /* 0.0 */
                                );
                            }
                        }
                    } else {
                        if !(m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, spd_timer))) != 0) {
                            {
                                let __t290 =
                                    pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                                {
                                    let __a = __t290;
                                    let __v = (m.r_f32(__t290) - Ps2F32::from_bits(0x3c83126f)/* 0.016 */);
                                    m.w_f32(__a, __v);
                                }
                            }
                            if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                                .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                            {
                                m.w_f32(
                                    pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                                    Ps2F32::from_bits(0x00000000), /* 0.0 */
                                );
                            }
                        }
                    }
                }
            }
            if ((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition2))) & 4u64) != 0) {
                {
                    let __t291 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                    {
                        let __a = __t291;
                        let __v = (m.r_f32(__t291) - Ps2F32::from_bits(0x3dcccccd)/* 0.1 */);
                        m.w_f32(__a, __v);
                    }
                }
                if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                    .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                {
                    m.w_f32(
                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                }
            }
            if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) <= 0i32) {
                {
                    let __t292 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                    {
                        let __a = __t292;
                        let __v = (m.r_f32(__t292) * Ps2F32::from_bits(0x3f7ae148)/* 0.98 */);
                        m.w_f32(__a, __v);
                    }
                }
                if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                    .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                {
                    m.w_f32(
                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                }
            }
            if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) <= 0i32) {
                {
                    let __t293 = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                    {
                        let __a = __t293;
                        let __v = (m.r_f32(__t293) * Ps2F32::from_bits(0x3f7ae148)/* 0.98 */);
                        m.w_f32(__a, __v);
                    }
                }
                if (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                    .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                {
                    m.w_f32(
                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                }
            }
            if ((((m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_r))) <= 0i32)
                || (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, life_l))) <= 0i32))
                && (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
                    .ps2_lt(Ps2F32::from_bits(0x3dcccccd) /* 0.1 */))
                && (m.r_i32(0x4b1d0cu32) != 0))
            {
                m.w_u8(pCf2.wrapping_add(off!(CTRL02_FREE, race_abort_flg)), 1u8);
            }
            if ((m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, slide_timer))) as i32) == (-16i32)) {
                naiseki = {
                    let __t294: i32 = (m.r_i16(
                        (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */),
                    ) as i32);
                    let __t295: u32 = ({
                        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(off!(classMODEL_BASE, mpWmat));
                        m.r_u32(__a)
                    })
                    .wrapping_add(0xc0);
                    ctrl01_move_main_29c150__slide_naiseki(m, __t294, __t295)
                };
                naiseki = (if naiseki.ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */) {
                    (-naiseki)
                } else {
                    naiseki
                });
                naiseki = (Ps2F32::from_bits(0x3f800000) /* 1.0 */ - naiseki);
                speed_c = (Ps2F32::from_bits(0x40000000) /* 2.0 */ * (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)) / m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z)))));
                if (Ps2F32::from_bits(0x3f800000)/* 1.0 */).ps2_lt(speed_c) {
                    speed_c = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                }
                if ((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition))) & 16u64) != 0) {
                    m.w_i8(pCf.wrapping_add(off!(CTRL01_FREE, slide_timer)), 8i8);
                    m.w_i16(
                        pCf.wrapping_add(off!(CTRL01_FREE, slide_dir)),
                        ((naiseki * (Ps2F32::from_bits(0xc0200000) /* -2.5 */ * speed_c)).to_i32()
                            as i16),
                    );
                    {
                        let __t296 = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                        {
                            let __a = __t296;
                            let __v = (m.r_f32(__t296) / Ps2F32::from_bits(0x40000000)/* 2.0 */);
                            m.w_f32(__a, __v);
                        }
                    }
                    {
                        let __t297 = pCf.wrapping_add(off!(CTRL01_FREE, stamina));
                        {
                            let __a = __t297;
                            let __v = (m.r_i32(__t297)).wrapping_sub(0x1000i32);
                            m.w_i32(__a, __v);
                        }
                    }
                    if {
                        let __t298: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                        ctrl01_move_main_29c150__se_area_check(m, __t298)
                    } {
                        {
                            let __t299: u32 = 0x140a0b00u32;
                            let __t300: u32 = 0u32;
                            let __t301: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            let __t302: u32 = 0u32;
                            let __t303: i8 = 0i8;
                            let __t304: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t299),
                                        rt::sx(__t300),
                                        rt::sx(__t301),
                                        rt::sx(__t302),
                                        __t303 as i64 as u64,
                                        __t304 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                } else {
                    if ((m.r_u64(pChar.wrapping_add(off!(classWORK_CORE, mCondition))) & 32u64)
                        != 0)
                    {
                        m.w_i8(pCf.wrapping_add(off!(CTRL01_FREE, slide_timer)), 8i8);
                        m.w_i16(
                            pCf.wrapping_add(off!(CTRL01_FREE, slide_dir)),
                            ((naiseki * (Ps2F32::from_bits(0x40200000) /* 2.5 */ * speed_c))
                                .to_i32() as i16),
                        );
                        {
                            let __t305 = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                            {
                                let __a = __t305;
                                let __v =
                                    (m.r_f32(__t305) / Ps2F32::from_bits(0x40000000)/* 2.0 */);
                                m.w_f32(__a, __v);
                            }
                        }
                        {
                            let __t306 = pCf.wrapping_add(off!(CTRL01_FREE, stamina));
                            {
                                let __a = __t306;
                                let __v = (m.r_i32(__t306)).wrapping_sub(0x1000i32);
                                m.w_i32(__a, __v);
                            }
                        }
                        if {
                            let __t307: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                            ctrl01_move_main_29c150__se_area_check(m, __t307)
                        } {
                            {
                                let __t308: u32 = 0x140a0b00u32;
                                let __t309: u32 = 0u32;
                                let __t310: u32 = (pChar
                                    .wrapping_add(off!(classOBJ_MODEL, mModel)))
                                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                                let __t311: u32 = 0u32;
                                let __t312: i8 = 0i8;
                                let __t313: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t308),
                                            rt::sx(__t309),
                                            rt::sx(__t310),
                                            rt::sx(__t311),
                                            __t312 as i64 as u64,
                                            __t313 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                        }
                    }
                }
                if (m.r_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina))) < 0i32) {
                    m.w_i32(pCf.wrapping_add(off!(CTRL01_FREE, stamina)), 0i32);
                }
            } else {
                {
                    let __t314 = pCf.wrapping_add(off!(CTRL01_FREE, slide_timer));
                    {
                        let __a = __t314;
                        let __v = ((m.r_i8(__t314) as i32).wrapping_sub(1i32) as i8);
                        m.w_i8(__a, __v);
                    }
                }
                if ((m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, slide_timer))) as i32) >= 0i32) {
                    {
                        let __t315 = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                        {
                            let __a = __t315;
                            let __v = (m.r_f32(__t315)
                                + Ps2F32::from_i32(
                                    m.r_i16(pCf.wrapping_add(off!(CTRL01_FREE, slide_dir))) as i32,
                                ));
                            m.w_f32(__a, __v);
                        }
                    }
                    pOf = {
                        let __a = pOm.wrapping_add(off!(classOM, mpFree));
                        m.r_u32(__a)
                    };
                    {
                        let __t316: u32 = pOf.wrapping_add(off!(OM0A_FREE, pos_wheel));
                        let __t317: u32 = 5u32;
                        {
                            let _ = m.call(0x1ce650, &[rt::sx(__t316), rt::sx(__t317)], &[]);
                        }
                    };
                    {
                        let __t318: u32 =
                            (pOf.wrapping_add(off!(OM0A_FREE, pos_wheel))).wrapping_add(0x10);
                        let __t319: u32 = 5u32;
                        {
                            let _ = m.call(0x1ce650, &[rt::sx(__t318), rt::sx(__t319)], &[]);
                        }
                    };
                }
            }
            if (m.r_i32(0x4b1d0cu32) != 0) {
                if !((m.r_i32(0x552548u32) & 8i32) != 0) {
                    {
                        let __t320: u32 = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar)));
                        {
                            let _ = m.call(0x29b2e0, &[rt::sx(__t320)], &[]);
                        }
                    };
                }
                if (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))) != 0) {
                    dir = {
                        let __t321: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                        let __t322: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                        let __t323: Ps2F32 = {
                            let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))))
                                .wrapping_add(off!(RACE_ROUTE_NODE, dir_vec));
                            m.r_f32(__a)
                        };
                        let __t324: Ps2F32 = {
                            let __a = ((m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))))
                                .wrapping_add(off!(RACE_ROUTE_NODE, dir_vec)))
                            .wrapping_add(8);
                            m.r_f32(__a)
                        };
                        (m.call(0x132190, &[], &[__t321, __t322, __t323, __t324]).0 as i16)
                    };
                    if !((m.r_i32(0x552548u32) & 8i32) != 0) {
                        if (({
                            let __t325: i16 = m.r_i16(
                                (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                                    .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */),
                            );
                            let __t326: i16 = dir;
                            let __t327: i16 = 0x6b8i16;
                            (m.call(
                                0x131c80,
                                &[
                                    __t325 as i64 as u64,
                                    __t326 as i64 as u64,
                                    __t327 as i64 as u64,
                                ],
                                &[],
                            )
                            .0 as i32)
                        } as i16)
                            != 0)
                        {
                            {
                                let __a = 0x4b1d18u32;
                                let __v = ((m.r_i16(0x4b1d18u32) as i32).wrapping_add(1i32) as i16);
                                m.w_i16(__a, __v);
                            }
                            if ((m.r_i16(0x4b1d18u32) as i32) > 50i32) {
                                m.w_i16(0x4b1d18u32, 0i16);
                            }
                            if ((m.r_i16(0x4b1d18u32) as i32) < 30i32) {
                                {
                                    let __t328: u8 = 8u8;
                                    {
                                        let _ = m.call(0x1fdf10, &[__t328 as u64], &[]);
                                    }
                                };
                            }
                        } else {
                            m.w_i16(0x4b1d18u32, 0i16);
                        }
                    }
                }
                if (({
                    let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pRace_ctrl))))
                        .wrapping_add(off!(classWORK_CORE, mRno2));
                    m.r_u8(__a)
                } as i32)
                    != 1i32)
                {
                    if ((m.r_i8(pCf2.wrapping_add(off!(CTRL02_FREE, race_no))) as i32) != 5i32) {
                        {
                            let __t329: u32 = pCtrl;
                            {
                                let _ = m.call(0x29b750, &[rt::sx(__t329)], &[]);
                            }
                        };
                    }
                    if ((m.r_i32(0x552548u32) & 4i32) != 0) {
                        {
                            let __t330 =
                                pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                            {
                                let __a = __t330;
                                let __v =
                                    (m.r_f32(__t330) * Ps2F32::from_bits(0x3f7ef9db)/* 0.996 */);
                                m.w_f32(__a, __v);
                            }
                        }
                    }
                } else {
                    if ((m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, mode))) != 0)
                        && ({
                            pTc2 = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pTarget_ctrl)));
                            let __t331: u32 = pTc2;
                            __t331
                        } != 0))
                    {
                        pTf_3 = m.r_u32(pTc2.wrapping_add(off!(classCTRL, mpFree)));
                        if ((({
                            let __a = (m.r_u32(pTf_3.wrapping_add(off!(CTRL01_FREE, pChar))))
                                .wrapping_add(off!(classCHARACTER, mLife));
                            m.r_i16(__a)
                        } as i32)
                            > 0i32)
                            && !(speed_down_flg != 0))
                        {
                            if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, total_dist))))
                                .ps2_lt(m.r_f32(pTf_3.wrapping_add(off!(CTRL01_FREE, total_dist))))
                            {
                                t = m.r_f32(pTc2.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
                                m_ =
                                    m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
                                if m_.ps2_lt(t) {
                                    m.w_f32(
                                        pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                                        (m_ + (((Ps2F32::from_bits(0x3f99999a) /* 1.2 */ * t)
                                            - m_)
                                            / Ps2F32::from_bits(0x41200000)/* 10.0 */)),
                                    );
                                }
                            } else {
                                t_2 =
                                    m.r_f32(pTc2.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
                                m__2 =
                                    m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
                                if (t_2.ps2_lt(m__2)
                                    && (Ps2F32::from_bits(0x41200000)/* 10.0 */).ps2_lt(t_2))
                                {
                                    m.w_f32(
                                        pTc2.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */),
                                        (t_2 + (((Ps2F32::from_bits(0x3f99999a) /* 1.2 */ * m__2)
                                            - t_2)
                                            / Ps2F32::from_bits(0x41200000)/* 10.0 */)),
                                    );
                                }
                            }
                        }
                    }
                }
            } else {
                if (({
                    let __a = (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pRace_ctrl))))
                        .wrapping_add(off!(classWORK_CORE, mRno2));
                    m.r_u8(__a)
                } as i32)
                    != 1i32)
                {
                    {
                        let __t332: u32 = pCtrl;
                        {
                            let _ = m.call(0x29b750, &[rt::sx(__t332)], &[]);
                        }
                    };
                    if ((m.r_i32(0x552548u32) & 2i32) != 0) {
                        {
                            let __t333 =
                                pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                            {
                                let __a = __t333;
                                let __v =
                                    (m.r_f32(__t333) * Ps2F32::from_bits(0x3f7ef9db)/* 0.996 */);
                                m.w_f32(__a, __v);
                            }
                        }
                    }
                } else {
                    if (m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pNode))) != 0) {
                        {
                            let __t334: u32 = pCtrl;
                            {
                                let _ = m.call(0x29b750, &[rt::sx(__t334)], &[]);
                            }
                        };
                    }
                }
            }
        }
        {
            a = {
                let __a = 0x45aff0u32.wrapping_add(
                    (m.r_i8(pCf.wrapping_add(off!(CTRL01_FREE, chariot_kind))) as u32)
                        .wrapping_mul(0x20),
                );
                m.r_f32(__a)
            };
            if (if (m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */)))
                .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
            {
                (-(m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */))))
            } else {
                m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */))
            })
            .ps2_lt(a)
            {
                m.w_f32(
                    pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */),
                    Ps2F32::from_bits(0x00000000), /* 0.0 */
                );
            } else {
                if (m.r_i32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */)) > 0i32) {
                    {
                        let __t335 = pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                        {
                            let __a = __t335;
                            let __v = (m.r_f32(__t335) - a);
                            m.w_f32(__a, __v);
                        }
                    }
                } else {
                    {
                        let __t336 = pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                        {
                            let __a = __t336;
                            let __v = (m.r_f32(__t336) + a);
                            m.w_f32(__a, __v);
                        }
                    }
                }
            }
        }
        if (if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))
            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
        {
            (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)))))
        } else {
            m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)))
        })
        .ps2_lt(Ps2F32::from_bits(0x3e4ccccd) /* 0.2 */)
        {
            m.w_f32(
                pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)),
                Ps2F32::from_bits(0x00000000), /* 0.0 */
            );
        } else {
            if (Ps2F32::from_bits(0x00000000)/* 0.0 */)
                .ps2_lt(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))
            {
                {
                    let __t337 = pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x));
                    {
                        let __a = __t337;
                        let __v = (m.r_f32(__t337) - Ps2F32::from_bits(0x3e4ccccd)/* 0.2 */);
                        m.w_f32(__a, __v);
                    }
                }
            } else {
                {
                    let __t338 = pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x));
                    {
                        let __a = __t338;
                        let __v = (m.r_f32(__t338) + Ps2F32::from_bits(0x3e4ccccd)/* 0.2 */);
                        m.w_f32(__a, __v);
                    }
                }
            }
        }
        if (if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x))))
            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
        {
            (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)))))
        } else {
            m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)))
        })
        .ps2_lt(Ps2F32::from_bits(0x3e0f5c29) /* 0.14 */)
        {
            m.w_f32(
                pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)),
                Ps2F32::from_bits(0x00000000), /* 0.0 */
            );
        } else {
            {
                let __t339 = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x));
                {
                    let __a = __t339;
                    let __v = (m.r_f32(__t339) * Ps2F32::from_bits(0x3f7851ec)/* 0.97 */);
                    m.w_f32(__a, __v);
                }
            }
        }
        if (if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx))))
            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
        {
            (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))))
        } else {
            m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)))
        })
        .ps2_lt(Ps2F32::from_bits(0x3e0f5c29) /* 0.14 */)
        {
            m.w_f32(
                pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx)),
                Ps2F32::from_bits(0x00000000), /* 0.0 */
            );
        } else {
            {
                let __t340 = pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx));
                {
                    let __a = __t340;
                    let __v = (m.r_f32(__t340) * Ps2F32::from_bits(0x3f7851ec)/* 0.97 */);
                    m.w_f32(__a, __v);
                }
            }
        }
        if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z))))
            .ps2_lt(m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)))
        {
            {
                let __a = pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                let __v = ((m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */))
                    + m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_max_z))))
                    / Ps2F32::from_bits(0x40000000)/* 2.0 */);
                m.w_f32(__a, __v);
            }
        }
        spd_z = m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
        if rt::ftrue(spd_z) {
            if spd_z.ps2_lt(Ps2F32::from_bits(0x40a00000) /* 5.0 */) {
                spd_z = Ps2F32::from_bits(0x40a00000) /* 5.0 */;
            } else {
                if spd_z.ps2_lt(Ps2F32::from_bits(0x41200000) /* 10.0 */) {
                    spd_z = Ps2F32::from_bits(0x41200000) /* 10.0 */;
                }
            }
        }
        {
            let __t341: u32 = pCtrl;
            let __t342: Ps2F32 = (((m
                .r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */))
                + m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x))))
                + m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x))))
                + m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_xx))));
            let __t343: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
            let __t344: Ps2F32 = (spd_z
                - (if (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)))
                    / Ps2F32::from_bits(0x40000000)/* 2.0 */)
                .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
                {
                    (-(m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)))
                        / Ps2F32::from_bits(0x40000000)/* 2.0 */))
                } else {
                    (m.r_f32(pCf.wrapping_add(off!(CTRL01_FREE, spd_adj_x)))
                        / Ps2F32::from_bits(0x40000000)/* 2.0 */)
                }));
            {
                let _ = m.call(0x1322c0, &[rt::sx(__t341)], &[__t342, __t343, __t344]);
            }
        };
    }
    if (wheel_break_flg != 0) {
        {
            let __t345: u32 = 0x70a0b00u32;
            let __t346: u32 = 0u32;
            let __t347: u32 = (pChar.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
            let __t348: u32 = 0u32;
            let __t349: i8 = 0i8;
            let __t350: u8 = 0u8;
            {
                let _ = m.call(
                    0x22ba60,
                    &[
                        rt::sx(__t345),
                        rt::sx(__t346),
                        rt::sx(__t347),
                        rt::sx(__t348),
                        __t349 as i64 as u64,
                        __t350 as u64,
                    ],
                    &[],
                );
            }
        };
    }
    m.w_u32(pCf.wrapping_add(off!(CTRL01_FREE, pGet_wep)), 0x0u32);
    if (m.r_i32(0x4b1d0cu32) != 0) {
        wep_dist0 = Ps2F32::from_bits(0x43960000) /* 300.0 */;
        pList = m.r_u32(0x4e69f0u32);
        'l0: loop {
            m.step();
            if !(pList != 0) {
                break;
            }
            'c0: {
                {
                    let __t351: u32 = (fp + 0);
                    let __t352: u32 = ((m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, pChar))))
                        .wrapping_add(off!(classOBJ_MODEL, mModel)))
                    .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                    ctrl01_move_main_29c150__vu0copyvectormovew(m, __t351, __t352)
                };
                m.w_f32(
                    (fp + 0).wrapping_add(4),
                    Ps2F32::from_bits(0x00000000), /* 0.0 */
                );
                pWep = m.r_u32(pList.wrapping_add(off!(WORK_MAN_LIST, pObj)));
                if !(((m.r_u8(pWep.wrapping_add(off!(classWORK_CORE, mBe_flag))) as i32) & 8i32)
                    != 0)
                {
                    's1: {
                        match (m.r_i8(pWep.wrapping_add(off!(classWEAPON, mParent_jnt_status)))
                            as i32)
                        {
                            2i32 => {
                                if ((((m.r_u32(pWep.wrapping_add(off!(classWEAPON, mpParent)))
                                    != 0)
                                    && !(m.r_i8(
                                        pWep.wrapping_add(off!(classWEAPON, mParent_wep_no)),
                                    ) != 0))
                                    && (({
                                        let __a = (m
                                            .r_u32(pWep.wrapping_add(off!(classWEAPON, mpParent))))
                                        .wrapping_add(off!(classWORK_CORE, mGroup));
                                        m.r_u8(__a)
                                    } as i32)
                                        == 2i32))
                                    && (({
                                        let __a = (m
                                            .r_u32(pWep.wrapping_add(off!(classWEAPON, mpParent))))
                                        .wrapping_add(off!(classWORK_CORE, mId));
                                        m.r_u8(__a)
                                    } as i32)
                                        == 244i32))
                                {
                                    break 's1;
                                }
                                break 'c0;
                            }
                            0i32 => {}
                            _ => {
                                break 'c0;
                            }
                        }
                    }
                    {
                        let __t353: u32 = (fp + 0x10);
                        let __t354: u32 = (pWep.wrapping_add(off!(classOBJ_MODEL, mModel)))
                            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
                        ctrl01_move_main_29c150__vu0copyvectormovew(m, __t353, __t354)
                    };
                    m.w_f32(
                        (fp + 0x10).wrapping_add(4),
                        Ps2F32::from_bits(0x00000000), /* 0.0 */
                    );
                    wep_dist1 = {
                        let __t355: u32 = (fp + 0);
                        let __t356: u32 = (fp + 0x10);
                        m.call(0x132bb0, &[rt::sx(__t355), rt::sx(__t356)], &[]).1
                    };
                    if wep_dist1.ps2_lt(wep_dist0) {
                        m.w_u32(pCf.wrapping_add(off!(CTRL01_FREE, pGet_wep)), pWep);
                        wep_dist0 = wep_dist1;
                    }
                }
            }
            pList = m.r_u32(pList.wrapping_add(off!(WORK_MAN_LIST, pNext)));
        }
    }
    if (pChar != 0) {
        {
            let __a = pChar.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
            let __v = m.r_u32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
            m.w_u32(__a, __v);
        }
        {
            let __a = pChar.wrapping_add(off!(classCHARACTER, mObj_adj_flag));
            let __v = {
                let __a = pOm.wrapping_add(off!(classCHARACTER, mObj_adj_flag));
                m.r_i32(__a)
            };
            m.w_i32(__a, __v);
        }
        {
            let __a = pChar.wrapping_add(off!(classCHARACTER, mScr_adj_flag));
            let __v = {
                let __a = pOm.wrapping_add(off!(classCHARACTER, mScr_adj_flag));
                m.r_i32(__a)
            };
            m.w_i32(__a, __v);
        }
    }
    {
        let __t357: u32 = (fp + 0x20);
        let __t358: i16 = m.r_i16(
            (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */),
        );
        {
            let _ = m.call(0x133230, &[rt::sx(__t357), __t358 as i64 as u64], &[]);
        }
    };
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 2i32) {
            break;
        }
        pEm = m.r_u32(
            (pCf.wrapping_add(off!(CTRL01_FREE, pEm))).wrapping_add((i as u32).wrapping_mul(4)),
        );
        if (pEm != 0) {
            {
                let __a = pEm.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
                let __v = m.r_u32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */));
                m.w_u32(__a, __v);
            }
            {
                let __a = pEm.wrapping_add(0x244 /* classOBJ_MODEL::mSpd_y */);
                let __v = m.r_u32(pCf.wrapping_add(off!(CTRL01_FREE, slide_spd_x)));
                m.w_u32(__a, __v);
            }
            {
                let __a = pEm.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
                let __v = m.r_u32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */));
                m.w_u32(__a, __v);
            }
            if ({
                let __a = pOm.wrapping_add(off!(classCHARACTER, mScr_adj_flag));
                m.r_i32(__a)
            } < 0i32)
            {
                if !({
                    let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree0));
                    m.r_u8(__a)
                } != 0)
                {
                    {
                        let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree1));
                        let __v = (attr as u8);
                        m.w_u8(__a, __v);
                    }
                } else {
                    if ((!((({
                        let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree0));
                        m.r_u8(__a)
                    } as i32)
                        & 1i32)
                        != 0)
                        && (dir_y0 < 0i32))
                        || (((({
                            let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree0));
                            m.r_u8(__a)
                        } as i32)
                            & 1i32)
                            != 0)
                            && (dir_y0 > 0i32)))
                    {
                        if ((attr & 15i32) > 1i32) {
                            {
                                let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree1));
                                let __v = (((attr & 240i32) | 1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        } else {
                            {
                                let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree1));
                                let __v = 0u8;
                                m.w_u8(__a, __v);
                            }
                        }
                    } else {
                        {
                            let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree1));
                            let __v = (attr as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            } else {
                {
                    let __a = pEm.wrapping_add(off!(classWORK_CORE, mFree1));
                    let __v = 0u8;
                    m.w_u8(__a, __v);
                }
            }
        }
        i = i.wrapping_add(1i32);
    }
    {
        let __t359: u32 = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
        let __t360: u32 = (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
            .wrapping_add(0x40 /* classMODEL_BASE::mPos_x */);
        ctrl01_move_main_29c150__scevu0copyvector(m, __t359, __t360)
    };
    {
        sx = (if (m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */)))
            .ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */)
        {
            (-(m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */))))
        } else {
            m.r_f32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */))
        });
        r = rt::f32_from_u32((ctrl01_move_main_29c150__rand_get(m) & 255u32));
        {
            let __t361 = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x44 /* classMODEL_BASE::mPos_y */);
            {
                let __a = __t361;
                let __v = (m.r_f32(__t361)
                    + ((r
                        * (m.r_f32(pCtrl.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */)) + sx))
                        / Ps2F32::from_bits(0x45000000)/* 2048.0 */));
                m.w_f32(__a, __v);
            }
        }
    }
    {
        let __a = (pOm.wrapping_add(off!(classOBJ_MODEL, mModel)))
            .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */);
        let __v = m.r_i16(
            (pCtrl.wrapping_add(off!(classOBJ_MODEL, mModel)))
                .wrapping_add(0x62 /* classMODEL_BASE::mDir_y */),
        );
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */);
        let __v = m.r_u32(pCtrl.wrapping_add(0x240 /* classOBJ_MODEL::mSpd_x */));
        m.w_u32(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x248 /* classOBJ_MODEL::mSpd_z */);
        let __v = spd_z;
        m.w_f32(__a, __v);
    }
    m.leave(fp);
}

fn ctrl01_move_main_29c150__slide_naiseki(m: &mut Mem<'_>, mut d: i32, mut wmat: u32) -> Ps2F32 {
    let fp = m.enter(0x60);
    {
        let __t1: u32 = (fp + 0x20);
        let __t2: u32 = wmat;
        ctrl01_move_main_29c150__scevu0copymatrix(m, __t1, __t2)
    };
    m.w_f32(
        (fp + 0x20).wrapping_add(0x30),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        ((fp + 0x20).wrapping_add(0x30)).wrapping_add(4),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        ((fp + 0x20).wrapping_add(0x30)).wrapping_add(8),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        ((fp + 0x20).wrapping_add(0x30)).wrapping_add(0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    {
        let __t3: u32 = (fp + 0);
        let __t4: u32 = 0x45b170u32;
        let __t5: i16 = (d as i16);
        ctrl01_move_main_29c150__rot_y(m, __t3, __t4, __t5)
    };
    {
        let __t6: u32 = (fp + 0x10);
        let __t7: u32 = (fp + 0x20);
        let __t8: u32 = 0x45b170u32;
        {
            let _ = m.call(0x103000, &[rt::sx(__t6), rt::sx(__t7), rt::sx(__t8)], &[]);
        }
    };
    {
        let __t9: u32 = (fp + 0x10);
        let __t10: u32 = (fp + 0x10);
        {
            let _ = m.call(0x1030c0, &[rt::sx(__t9), rt::sx(__t10)], &[]);
        }
    };
    {
        let __r = (m.r_f32((fp + 0x10))).mul_sub(
            m.r_f32((fp + 0).wrapping_add(8)),
            (m.r_f32((fp + 0)) * m.r_f32((fp + 0x10).wrapping_add(8))),
        );
        m.leave(fp);
        return __r;
    }
}

fn ctrl01_move_main_29c150__scevu0copymatrix(m: &mut Mem<'_>, mut m0: u32, mut m1: u32) {
    let mut t: i128 = 0i128;
    {
        let mut r__t1: u128 = 0u128;
        let mut r__t2: u128 = rt::sx((m0) as u32) as u128;
        let mut r__t3: u128 = rt::sx((m1) as u32) as u128;
        // lq %0,0(%2)
        r__t1 = m.r_u128((r__t3 as u32));
        // sq %0,0(%1)
        m.w_u128((r__t2 as u32), r__t1);
        // lq %0,16(%2)
        r__t1 = m.r_u128((r__t3 as u32).wrapping_add(16u32));
        // sq %0,16(%1)
        m.w_u128((r__t2 as u32).wrapping_add(16u32), r__t1);
        // lq %0,32(%2)
        r__t1 = m.r_u128((r__t3 as u32).wrapping_add(32u32));
        // sq %0,32(%1)
        m.w_u128((r__t2 as u32).wrapping_add(32u32), r__t1);
        // lq %0,48(%2)
        r__t1 = m.r_u128((r__t3 as u32).wrapping_add(48u32));
        // sq %0,48(%1)
        m.w_u128((r__t2 as u32).wrapping_add(48u32), r__t1);
        t = (r__t1 as i128);
    }
}

fn ctrl01_move_main_29c150__rot_y(m: &mut Mem<'_>, mut v0: u32, mut v1: u32, mut dir: i16) {
    let mut s: Ps2F32 = Ps2F32::ZERO;
    let mut c: Ps2F32 = Ps2F32::ZERO;
    let mut x: Ps2F32 = Ps2F32::ZERO;
    s = {
        let __t1: i16 = dir;
        ctrl01_move_main_29c150__sinf(m, __t1)
    };
    c = {
        let __t2: i16 = dir;
        ctrl01_move_main_29c150__cosf(m, __t2)
    };
    x = m.r_f32(v1);
    {
        let __a = v0;
        let __v = (m.r_f32(v1.wrapping_add(8))).mul_add(s, (x * c));
        m.w_f32(__a, __v);
    }
    {
        let __a = v0.wrapping_add(4);
        let __v = m.r_u32(v1.wrapping_add(4));
        m.w_u32(__a, __v);
    }
    {
        let __a = v0.wrapping_add(8);
        let __v = x.mul_sub(s, (m.r_f32(v1.wrapping_add(8)) * c));
        m.w_f32(__a, __v);
    }
}

fn ctrl01_move_main_29c150__sinf(m: &mut Mem<'_>, mut a: i16) -> Ps2F32 {
    return m.r_f32(0x4232f0u32.wrapping_add((((a as i32) & 0xfffi32) as u32).wrapping_mul(4)));
}

fn ctrl01_move_main_29c150__cosf(m: &mut Mem<'_>, mut a: i16) -> Ps2F32 {
    return m
        .r_f32(0x4232f0u32.wrapping_add(
            (((a as i32).wrapping_add(0x400i32) & 0xfffi32) as u32).wrapping_mul(4),
        ));
}

fn ctrl01_move_main_29c150__side_check(
    m: &mut Mem<'_>,
    mut pMy_pos: u32,
    mut dir: i16,
    mut pTgt_pos: u32,
) -> i32 {
    let fp = m.enter(0x20);
    m.w_f32((fp + 0), Ps2F32::from_bits(0x00000000) /* 0.0 */);
    m.w_f32(
        (fp + 0).wrapping_add(4),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(8),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    {
        let __t1: u32 = (fp + 0);
        let __t2: u32 = (fp + 0);
        let __t3: i16 = dir;
        {
            let _ = m.call(
                0x132390,
                &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                &[],
            );
        }
    };
    {
        let __t4: u32 = (fp + 0x10);
        let __t5: u32 = pTgt_pos;
        let __t6: u32 = pMy_pos;
        {
            let _ = m.call(0x103238, &[rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[]);
        }
    };
    {
        let __r = ((m.r_f32((fp + 0x10)))
            .mul_sub(
                m.r_f32((fp + 0).wrapping_add(8)),
                (m.r_f32((fp + 0)) * m.r_f32((fp + 0x10).wrapping_add(8))),
            )
            .to_i32() as i32);
        m.leave(fp);
        return __r;
    }
}

fn ctrl01_move_main_29c150__se_area_check(m: &mut Mem<'_>, mut pPos: u32) -> bool {
    let fp = m.enter(0x20);
    {
        let __t1: u32 = (fp + 0);
        let __t2: u32 = pPos;
        ctrl01_move_main_29c150__scevu0copyvector(m, __t1, __t2)
    };
    {
        let __t3: u32 = (fp + 0x10);
        let __t4: u32 = m.r_u32(0x507e20u32);
        ctrl01_move_main_29c150__scevu0copyvector(m, __t3, __t4)
    };
    m.w_f32(
        (fp + 0).wrapping_add(0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    m.w_f32(
        (fp + 0x10).wrapping_add(0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    if ({
        let __t5: u32 = (fp + 0);
        let __t6: u32 = (fp + 0x10);
        m.call(0x132b00, &[rt::sx(__t5), rt::sx(__t6)], &[]).1
    })
    .ps2_lt(Ps2F32::from_bits(0x453b8000) /* 3000.0 */)
    {
        {
            let __r = true;
            m.leave(fp);
            return __r;
        }
    }
    {
        let __r = false;
        m.leave(fp);
        return __r;
    }
}

fn ctrl01_move_main_29c150__scevu0copyvector(m: &mut Mem<'_>, mut v0: u32, mut v1: u32) {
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

fn ctrl01_move_main_29c150__rand_get(m: &mut Mem<'_>) -> u32 {
    return {
        {
            let __a = 0x4ec270u32;
            let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32))
                .wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32)))
            .wrapping_add(1u32)
                ^ 0x873ca9e5u32);
            m.w_u32(__a, __v);
        }
        let __t1: u32 = m.r_u32(0x4ec270u32);
        __t1
    };
}

fn ctrl01_move_main_29c150__add_wheel_ofs(m: &mut Mem<'_>, mut pPos: u32, mut dir: i32) {
    let fp = m.enter(0x10);
    m.w_f32((fp + 0), Ps2F32::from_bits(0x00000000) /* 0.0 */);
    m.w_f32(
        (fp + 0).wrapping_add(4),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(8),
        Ps2F32::from_bits(0x42a00000), /* 80.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    {
        let __t1: u32 = (fp + 0);
        let __t2: u32 = (fp + 0);
        let __t3: i16 = (dir as i16);
        {
            let _ = m.call(
                0x132390,
                &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                &[],
            );
        }
    };
    {
        let __t4: u32 = pPos;
        let __t5: u32 = pPos;
        let __t6: u32 = (fp + 0);
        {
            let _ = m.call(0x103220, &[rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[]);
        }
    };
    m.leave(fp);
}

fn ctrl01_move_main_29c150__vu0copyvectormovew(m: &mut Mem<'_>, mut v0: u32, mut v1: u32) {
    let mut t: i32 = 0i32;
    {
        let mut r__t1: u128 = rt::sx((v0) as u32) as u128;
        let mut r__t2: u128 = rt::sx((v1) as u32) as u128;
        let mut r__t3: u128 = (t) as i64 as u64 as u128;
        // lq %2,0(%1)
        r__t3 = m.r_u128((r__t2 as u32));
        // sq %2,0(%0)
        m.w_u128((r__t1 as u32), r__t3);
    }
}

pub(super) fn run_29c150(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        ctrl01_move_main_29c150_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, attacked_timer) == 0x5a);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, chariot_kind) == 0x2f);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, foot_sound_cnt) == 0x6d);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, level) == 0x2e);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, life_body) == 0x4a);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, life_l) == 0x38);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, life_max) == 0x30);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, life_r) == 0x34);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, mode) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, o_vs_s_muteki_timer) == 0x72);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pChar) == 0x4);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pEm) == 0x8);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pGet_wep) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pNode) == 0x64);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pOm) == 0x10);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pRace_ctrl) == 0x0);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, pTarget_ctrl) == 0x14);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, push_group) == 0x58);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, push_timer) == 0x50);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, route_dist) == 0x28);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, slide_dir) == 0x54);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, slide_spd_x) == 0x5c);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, slide_spd_xx) == 0x60);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, slide_timer) == 0x56);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, spd_adj_x) == 0x24);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, spd_max_z) == 0x20);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, spd_timer) == 0x44);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, stamina) == 0x40);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, stamina_max) == 0x3c);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, straight_flg) == 0x5b);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, top_keep_time) == 0x77);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, total_dist) == 0x68);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, vib_body_cnt) == 0x70);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, wheel_break_sound) == 0x6f);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, wheel_cure_timer) == 0x73);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, wheel_sound_cnt) == 0x6c);
    assert!(core::mem::offset_of!(sor_types::CTRL01_FREE, wheel_sound_tgl) == 0x6e);
    assert!(core::mem::offset_of!(sor_types::CTRL02_FREE, pPlayer) == 0x44);
    assert!(core::mem::offset_of!(sor_types::CTRL02_FREE, race_abort_flg) == 0x3b);
    assert!(core::mem::offset_of!(sor_types::CTRL02_FREE, race_no) == 0x5f);
    assert!(core::mem::offset_of!(sor_types::CTRL02_FREE, wait_flg) == 0x3c);
    assert!(core::mem::offset_of!(sor_types::HIT_WORK, damage_attr) == 0x78);
    assert!(core::mem::offset_of!(sor_types::HIT_WORK, pDamage_work) == 0x88);
    assert!(core::mem::offset_of!(sor_types::OM0A_FREE, pParent) == 0xd0);
    assert!(core::mem::offset_of!(sor_types::OM0A_FREE, pos_wheel) == 0xb0);
    assert!(core::mem::offset_of!(sor_types::RACE_ROUTE_NODE, dir_vec) == 0x20);
    assert!(core::mem::offset_of!(sor_types::RACE_ROUTE_NODE, order_id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::WORK_MAN_LIST, pNext) == 0x0);
    assert!(core::mem::offset_of!(sor_types::WORK_MAN_LIST, pObj) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classADJ_OBJ, mAdj_flag) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classADJ_OBJ, mAdj_flag_old) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classADJ_OBJ, mpOm_adr) == 0x28);
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mHit) == 0x430);
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mLife) == 0x382);
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mMuteki_flag) == 0x4cd);
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mObj_adj_flag) == 0x4c0);
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mScr_adj_flag) == 0x4c4);
    assert!(core::mem::offset_of!(sor_types::classCTRL, mpFree) == 0x3a4);
    assert!(core::mem::offset_of!(sor_types::classMODEL_BASE, mpWmat) == 0x90);
    assert!(core::mem::offset_of!(sor_types::classOBJ_MODEL, mAdj_obj) == 0x280);
    assert!(core::mem::offset_of!(sor_types::classOBJ_MODEL, mModel) == 0x50);
    assert!(core::mem::offset_of!(sor_types::classOM, mpFree) == 0x76c);
    assert!(core::mem::offset_of!(sor_types::classWEAPON, mParent_jnt_status) == 0x397);
    assert!(core::mem::offset_of!(sor_types::classWEAPON, mParent_wep_no) == 0x395);
    assert!(core::mem::offset_of!(sor_types::classWEAPON, mpParent) == 0x384);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mBe_flag) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mCondition) == 0x20);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mCondition2) == 0x30);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mFree0) == 0x18);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mFree1) == 0x19);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mGroup) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mId) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mRno1) == 0x15);
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mRno2) == 0x16);
};
