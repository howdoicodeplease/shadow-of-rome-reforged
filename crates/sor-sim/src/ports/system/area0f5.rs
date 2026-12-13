//! Draft translations of `area0f5` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `RoundEdge_SE_Controler_0f5` at `0x3fd2b0` (788 bytes), from `area0f5/3fd2b0_RoundEdge_SE_Controler_0f5.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn roundedge_se_controler_0f5_3fd2b0(g: &mut dyn Guest, rno: i32) {
    let mut m = Mem::new(g);
    roundedge_se_controler_0f5_3fd2b0_body(&mut m, rno)
}

fn roundedge_se_controler_0f5_3fd2b0_body(m: &mut Mem<'_>, mut rno: i32) {
    let fp = m.enter(0x10);
    let mut i: u8 = 0u8;
    let mut pPl: u32 = 0u32;
    let mut distance: Ps2F32 = Ps2F32::ZERO;
    let mut pList: u32 = 0u32;
    let mut pOm: u32 = 0u32;
    let mut se_cnt: u32 = 0u32;
    pPl = {
        let __t1: u32 = 0x4e69e0u32;
        let __t2: i32 = 0i32;
        let __t3: u32 = 0x0u32;
        (m.call(
            0x16e300,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    if (rno == 0i32) {
        i = 0u8;
        'l0: loop {
            m.step();
            if !((i as i32) < 2i32) {
                break;
            }
            m.w_i8(0x4b2040u32.wrapping_add((i as u32)), (-1i8));
            m.w_u32(0x4b2048u32.wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
            {
                let __t4: u8 = 2u8;
                {
                    let _ = m.call(0x229d50, &[__t4 as u64], &[]);
                }
            };
            i = ((i as i32).wrapping_add(1i32) as u8);
        }
    }
    se_cnt = 2u32;
    pList = m.r_u32((0x4e69e0u32/* classWORK_MAN::mpList */).wrapping_add(0x20));
    'l0: while (pList != 0) {
        m.step();
        pOm = m.r_u32(pList.wrapping_add(4 /* WORK_MAN_LIST::pChar */));
        if ((({
            let __a = pOm.wrapping_add(2 /* classOM::mId */);
            m.r_u8(__a)
        } as i32)
            == 73i32)
            && (((m.r_u8(pOm /* classOM::mFlag */) as i32) & 4i32) != 0))
        {
            i = 0u8;
            'l1: loop {
                m.step();
                if !((i as i32) < 2i32) {
                    break;
                }
                if ((m.r_u32(0x4b2048u32.wrapping_add((i as u32).wrapping_mul(4))) as u32) == 0u32)
                {
                    se_cnt = (i as u32);
                }
                if ((pOm as u32)
                    == (m.r_u32(0x4b2048u32.wrapping_add((i as u32).wrapping_mul(4))) as u32))
                {
                    break 'l1;
                }
                i = ((i as i32).wrapping_add(1i32) as u8);
            }
            if (({
                let __a = pOm.wrapping_add(0x382 /* classOM::mLife */);
                m.r_i16(__a)
            } as i32)
                <= 0i32)
            {
                if ((i as i32) != 2i32) {
                    {
                        let __t5: u32 = (((m.r_i8(0x4b2040u32.wrapping_add((i as u32))) as i32)
                            .wrapping_shl(24u32)
                            | 0x490b00i32) as u32);
                        let __t6: u32 = (pOm as u32);
                        {
                            let _ = m.call(0x22acf0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                        }
                    };
                    m.w_i8(0x4b2040u32.wrapping_add((i as u32)), (-1i8));
                    m.w_u32(0x4b2048u32.wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
                }
                pList = m.r_u32(pList /* WORK_MAN_LIST::next */);
                continue 'l0;
            }
            {
                let __t7: u32 = (fp + 0);
                let __t8: u32 =
                    m.r_u32(0x504cc0u32.wrapping_add(0x3160 /* classSNDSYS::mpListen_pos */));
                roundedge_se_controler_0f5_3fd2b0__vu0copyvector(m, __t7, __t8)
            };
            m.w_f32(
                (fp + 0).wrapping_add(0xc),
                Ps2F32::from_bits(0x3f800000), /* 1.0 */
            );
            distance = {
                let __t9: u32 = (fp + 0);
                let __t10: u32 = pOm.wrapping_add(0x90 /* classOM::mPos */);
                m.call(0x132b00, &[rt::sx(__t9), rt::sx(__t10)], &[]).1
            };
            if distance.ps2_lt(Ps2F32::from_bits(0x451c4000) /* 2500.0 */) {
                if ((i as i32) == 2i32) {
                    if (se_cnt != 2u32) {
                        {
                            let __t11: u32 = (((m.r_u8(0x4b1a84u32) as i32).wrapping_shl(24u32)
                                | 0x490b00i32)
                                as u32);
                            let __t12: u32 = (pOm as u32);
                            let __t13: u32 = pOm.wrapping_add(0x90 /* classOM::mPos */);
                            let __t14: u32 = 0u32;
                            let __t15: i8 = 0i8;
                            let __t16: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t11),
                                        rt::sx(__t12),
                                        rt::sx(__t13),
                                        rt::sx(__t14),
                                        __t15 as i64 as u64,
                                        __t16 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        {
                            let __a = 0x4b2040u32.wrapping_add(se_cnt);
                            let __v = (m.r_u8(0x4b1a84u32) as i8);
                            m.w_i8(__a, __v);
                        }
                        m.w_u32(0x4b2048u32.wrapping_add(se_cnt.wrapping_mul(4)), pOm);
                        {
                            let __a = 0x4b1a84u32;
                            let __v = ((m.r_u8(0x4b1a84u32) as i32).wrapping_add(3i32) as u8);
                            m.w_u8(__a, __v);
                        }
                        if ((m.r_u8(0x4b1a84u32) as i32) >= 14i32) {
                            m.w_u8(0x4b1a84u32, 8u8);
                        }
                    }
                } else {
                    {
                        let __t17: u32 = (((m.r_i8(0x4b2040u32.wrapping_add((i as u32))) as i32)
                            .wrapping_shl(24u32)
                            | 0x490b00i32) as u32);
                        let __t18: u32 = (pOm as u32);
                        let __t19: u32 = pOm.wrapping_add(0x90 /* classOM::mPos */);
                        let __t20: u32 = 4u32;
                        let __t21: i8 = 0i8;
                        let __t22: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t17),
                                    rt::sx(__t18),
                                    rt::sx(__t19),
                                    rt::sx(__t20),
                                    __t21 as i64 as u64,
                                    __t22 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
            } else {
                if ((i as i32) != 2i32) {
                    {
                        let __t23: u32 = (((m.r_i8(0x4b2040u32.wrapping_add((i as u32))) as i32)
                            .wrapping_shl(24u32)
                            | 0x490b00i32) as u32);
                        let __t24: u32 = (pOm as u32);
                        {
                            let _ = m.call(0x22acf0, &[rt::sx(__t23), rt::sx(__t24)], &[]);
                        }
                    };
                    m.w_i8(0x4b2040u32.wrapping_add((i as u32)), (-1i8));
                    m.w_u32(0x4b2048u32.wrapping_add((i as u32).wrapping_mul(4)), 0x0u32);
                }
            }
        }
        pList = m.r_u32(pList /* WORK_MAN_LIST::next */);
    }
    m.leave(fp);
}

fn roundedge_se_controler_0f5_3fd2b0__vu0copyvector(m: &mut Mem<'_>, mut v0: u32, mut v1: u32) {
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
        v0 = (r__t2 as u32);
    }
}

pub(super) fn run_3fd2b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        roundedge_se_controler_0f5_3fd2b0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `area0f5_prog` at `0x3fd950` (3168 bytes), from `area0f5/3fd950_area0f5_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0f5_prog_3fd950(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0f5_prog_3fd950_body(&mut m, pArea, rno)
}

fn area0f5_prog_3fd950_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let fp = m.enter(0x10);
    let mut ret: i32 = 0i32;
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    let mut ptr: u32 = 0u32;
    let mut pObj: u32 = 0u32;
    let mut pCmn: u32 = 0u32;
    let mut n: i32 = 0i32;
    m.w_f32((fp + 0), Ps2F32::from_bits(0x46097800) /* 8798.0 */);
    m.w_f32(
        (fp + 0).wrapping_add(4),
        Ps2F32::from_bits(0x43830000), /* 262.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(8),
        Ps2F32::from_bits(0x45e38000), /* 7280.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    if (rno == 0i32) {
        m.w_i32(0x5558d0u32, 1i32);
        if ((m.r_i16(0x4be2e0u32) as i32) == 0i32) {
            if ((m.r_u8(0x551402u32) as i32) == 2i32) {
                {
                    let __a = 0x4be320u32;
                    let __v = ({
                        let __t1: u32 = 0x4fe920u32;
                        let __t2: u16 = m.r_u16(0x4be2e8u32);
                        let __t3: u8 = 5u8;
                        (m.call(0x1fc410, &[rt::sx(__t1), __t2 as u64, __t3 as u64], &[])
                            .0 as i32)
                    })
                    .wrapping_mul(50i32);
                    m.w_i32(__a, __v);
                }
            } else {
                {
                    let __a = 0x4be320u32;
                    let __v = ({
                        let __t4: u32 = 0x4fe920u32;
                        let __t5: u16 = m.r_u16(0x4be2e8u32);
                        let __t6: u8 = 5u8;
                        (m.call(0x1fc410, &[rt::sx(__t4), __t5 as u64, __t6 as u64], &[])
                            .0 as i32)
                    })
                    .wrapping_mul(60i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_i32(0x4be324u32, 0i32);
        }
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                0i32 => {
                    {
                        let __a = 0x552230u32;
                        let __v = (m.r_u32(0x552230u32) & 0xfdffffffu32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t7: u32 = 0x551c00u32;
                        {
                            let _ = m.call(0x2f1fa0, &[rt::sx(__t7)], &[]);
                        }
                    };
                    j = 0i32;
                    'l1: loop {
                        m.step();
                        if !(j < 4i32) {
                            break;
                        }
                        i = 0i32;
                        'l2: loop {
                            m.step();
                            if !(i < 13i32) {
                                break;
                            }
                            m.w_i16(
                                ((((0x4be200u32
                                    .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                                .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(off!(PL_CMN_DATA, equip_wep)))
                                .wrapping_add((i as u32).wrapping_mul(8)))
                                .wrapping_add(off!(PL_EQIP_WEP, id)),
                                (-1i16),
                            );
                            m.w_u16(
                                ((((0x4be200u32
                                    .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                                .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(off!(PL_CMN_DATA, equip_wep)))
                                .wrapping_add((i as u32).wrapping_mul(8)))
                                .wrapping_add(off!(PL_EQIP_WEP, kind)),
                                0u16,
                            );
                            m.w_u16(
                                ((((0x4be200u32
                                    .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                                .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(off!(PL_CMN_DATA, equip_wep)))
                                .wrapping_add((i as u32).wrapping_mul(8)))
                                .wrapping_add(off!(PL_EQIP_WEP, life)),
                                0xffffu16,
                            );
                            i = i.wrapping_add(1i32);
                        }
                        if (({
                            let __t8: u32 = (0x4be200u32
                                .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                            .wrapping_add((j as u32).wrapping_mul(0x88));
                            area0f5_prog_3fd950__pl_item_lv(m, __t8)
                        } as i32)
                            == 1i32)
                        {
                            {
                                let __a = ((((0x4be200u32
                                    .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                                .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(off!(PL_CMN_DATA, equip_wep)))
                                .wrapping_add(0x60))
                                .wrapping_add(off!(PL_EQIP_WEP, id));
                                let __v = m.r_i16(
                                    ((0x4be200u32
                                        .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                                    .wrapping_add(0x220))
                                    .wrapping_add(off!(PL_CMN_DATA, kind)),
                                );
                                m.w_i16(__a, __v);
                            }
                            m.w_u16(
                                ((((0x4be200u32
                                    .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                                .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(off!(PL_CMN_DATA, equip_wep)))
                                .wrapping_add(0x60))
                                .wrapping_add(off!(PL_EQIP_WEP, kind)),
                                0u16,
                            );
                            m.w_u16(
                                ((((0x4be200u32
                                    .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                                .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(off!(PL_CMN_DATA, equip_wep)))
                                .wrapping_add(0x60))
                                .wrapping_add(off!(PL_EQIP_WEP, life)),
                                0xffffu16,
                            );
                        }
                        j = j.wrapping_add(1i32);
                    }
                    m.w_u8(0x4be2fcu32, 0u8);
                    {
                        let __t9: u32 = 0x55f830u32;
                        {
                            let _ = m.call(0x36eba0, &[rt::sx(__t9)], &[]);
                        }
                    };
                    {
                        let __t10: u32 = 0x55f830u32;
                        let __t11: u32 = 0x494df0u32;
                        let __t12: i32 = 1i32;
                        {
                            let _ = m.call(
                                0x36e950,
                                &[rt::sx(__t10), rt::sx(__t11), __t12 as i64 as u64],
                                &[],
                            );
                        }
                    };
                    m.w_u16(0x4b2030u32, 0u16);
                    {
                        let __a = 0x552548u32;
                        let __v = (m.r_u32(0x552548u32) | 1u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __a = 0x552548u32;
                        let __v = (m.r_u32(0x552548u32) | 2u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t13: u32 = 0x500c00u32;
                        let __t14: u32 = 0xf50u32;
                        let __t15: u32 = 0x0u32;
                        let __t16: u32 = 0u32;
                        let __t17: i8 = 0i8;
                        let __t18: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t13),
                                    rt::sx(__t14),
                                    rt::sx(__t15),
                                    rt::sx(__t16),
                                    __t17 as i64 as u64,
                                    __t18 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t19: i32 = rno;
                        {
                            let _ = m.call(0x3fd5d0, &[__t19 as i64 as u64], &[]);
                        }
                    };
                    {
                        let __t20: i32 = rno;
                        {
                            let _ = m.call(0x3fd2b0, &[__t20 as i64 as u64], &[]);
                        }
                    };
                }
                2i32 | 6i32 | 10i32 | 14i32 => {
                    {
                        let __t21: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d4440, &[rt::sx(__t21)], &[]);
                        }
                    };
                }
                4i32 => {
                    {
                        let __t22: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d4440, &[rt::sx(__t22)], &[]);
                        }
                    };
                    if (((m.r_u16(0x4b2030u32) as i32) & 1i32) != 0) {
                        {
                            let __t23: u32 = 70u32;
                            area0f5_prog_3fd950__flag_on(m, __t23)
                        };
                        {
                            let __a = 0x4b2030u32;
                            let __v = (((m.r_u16(0x4b2030u32) as i32) | 1i32) as u16);
                            m.w_u16(__a, __v);
                        }
                        if ({
                            ptr = {
                                let __t24: u32 = 0x4e8080u32;
                                let __t25: u8 = 2u8;
                                let __t26: u8 = 1u8;
                                let __t27: u8 = 1u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t24), __t25 as u64, __t26 as u64, __t27 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t28: u32 = ptr;
                            __t28
                        } != 0)
                        {
                            {
                                let __t29 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t29;
                                    let __v = (((m.r_u16(__t29) as i32) & (-3i32)) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
                8i32 => {
                    {
                        let __t30: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d4440, &[rt::sx(__t30)], &[]);
                        }
                    };
                    if (((m.r_u16(0x4b2030u32) as i32) & 2i32) != 0) {
                        {
                            let __t31: u32 = 71u32;
                            area0f5_prog_3fd950__flag_on(m, __t31)
                        };
                        {
                            let __a = 0x4b2030u32;
                            let __v = (((m.r_u16(0x4b2030u32) as i32) | 2i32) as u16);
                            m.w_u16(__a, __v);
                        }
                        if ({
                            ptr = {
                                let __t32: u32 = 0x4e8080u32;
                                let __t33: u8 = 2u8;
                                let __t34: u8 = 1u8;
                                let __t35: u8 = 2u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t32), __t33 as u64, __t34 as u64, __t35 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t36: u32 = ptr;
                            __t36
                        } != 0)
                        {
                            {
                                let __t37 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t37;
                                    let __v = (((m.r_u16(__t37) as i32) & (-3i32)) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
                12i32 => {
                    {
                        let __t38: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d4440, &[rt::sx(__t38)], &[]);
                        }
                    };
                    if (((m.r_u16(0x4b2030u32) as i32) & 4i32) != 0) {
                        {
                            let __t39: u32 = 72u32;
                            area0f5_prog_3fd950__flag_on(m, __t39)
                        };
                        {
                            let __a = 0x4b2030u32;
                            let __v = (((m.r_u16(0x4b2030u32) as i32) | 4i32) as u16);
                            m.w_u16(__a, __v);
                        }
                        if ({
                            ptr = {
                                let __t40: u32 = 0x4e8080u32;
                                let __t41: u8 = 2u8;
                                let __t42: u8 = 1u8;
                                let __t43: u8 = 3u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t40), __t41 as u64, __t42 as u64, __t43 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t44: u32 = ptr;
                            __t44
                        } != 0)
                        {
                            {
                                let __t45 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t45;
                                    let __v = (((m.r_u16(__t45) as i32) & (-3i32)) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
                16i32 => {
                    {
                        let __t46: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d4440, &[rt::sx(__t46)], &[]);
                        }
                    };
                    if (((m.r_u16(0x4b2030u32) as i32) & 8i32) != 0) {
                        {
                            let __t47: u32 = 73u32;
                            area0f5_prog_3fd950__flag_on(m, __t47)
                        };
                        {
                            let __a = 0x4b2030u32;
                            let __v = (((m.r_u16(0x4b2030u32) as i32) | 8i32) as u16);
                            m.w_u16(__a, __v);
                        }
                        if ({
                            ptr = {
                                let __t48: u32 = 0x4e8080u32;
                                let __t49: u8 = 2u8;
                                let __t50: u8 = 1u8;
                                let __t51: u8 = 4u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t48), __t49 as u64, __t50 as u64, __t51 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t52: u32 = ptr;
                            __t52
                        } != 0)
                        {
                            {
                                let __t53 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t53;
                                    let __v = (((m.r_u16(__t53) as i32) & (-3i32)) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                    {
                        let __t54: u32 = 0x8020c00u32;
                        let __t55: u32 = 0xf50u32;
                        let __t56: u32 = (fp + 0);
                        let __t57: u32 = 0u32;
                        let __t58: i8 = 0i8;
                        let __t59: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t54),
                                    rt::sx(__t55),
                                    rt::sx(__t56),
                                    rt::sx(__t57),
                                    __t58 as i64 as u64,
                                    __t59 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
                1i32 => {
                    if ({
                        ptr = {
                            let __t60: u32 = 0x4e8080u32;
                            let __t61: u8 = 2u8;
                            let __t62: u8 = 1u8;
                            let __t63: u8 = 1u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t60), __t61 as u64, __t62 as u64, __t63 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t64: u32 = ptr;
                        __t64
                    } != 0)
                    {
                        {
                            let __t65 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t65;
                                let __v = (((m.r_u16(__t65) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __a = 0x53e304u32;
                        let __v = (m.r_u32(0x53e304u32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t66: i32 = rno;
                        {
                            let _ = m.call(0x3fd2b0, &[__t66 as i64 as u64], &[]);
                        }
                    };
                }
                5i32 => {
                    if ({
                        ptr = {
                            let __t67: u32 = 0x4e8080u32;
                            let __t68: u8 = 2u8;
                            let __t69: u8 = 1u8;
                            let __t70: u8 = 2u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t67), __t68 as u64, __t69 as u64, __t70 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t71: u32 = ptr;
                        __t71
                    } != 0)
                    {
                        {
                            let __t72 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t72;
                                let __v = (((m.r_u16(__t72) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __a = 0x53e304u32;
                        let __v = (m.r_u32(0x53e304u32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t73: i32 = rno;
                        {
                            let _ = m.call(0x3fd2b0, &[__t73 as i64 as u64], &[]);
                        }
                    };
                }
                9i32 => {
                    if ({
                        ptr = {
                            let __t74: u32 = 0x4e8080u32;
                            let __t75: u8 = 2u8;
                            let __t76: u8 = 1u8;
                            let __t77: u8 = 3u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t74), __t75 as u64, __t76 as u64, __t77 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t78: u32 = ptr;
                        __t78
                    } != 0)
                    {
                        {
                            let __t79 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t79;
                                let __v = (((m.r_u16(__t79) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __a = 0x53e304u32;
                        let __v = (m.r_u32(0x53e304u32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t80: i32 = rno;
                        {
                            let _ = m.call(0x3fd2b0, &[__t80 as i64 as u64], &[]);
                        }
                    };
                }
                13i32 => {
                    if ({
                        ptr = {
                            let __t81: u32 = 0x4e8080u32;
                            let __t82: u8 = 2u8;
                            let __t83: u8 = 1u8;
                            let __t84: u8 = 4u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t81), __t82 as u64, __t83 as u64, __t84 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t85: u32 = ptr;
                        __t85
                    } != 0)
                    {
                        {
                            let __t86 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t86;
                                let __v = (((m.r_u16(__t86) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __a = 0x53e304u32;
                        let __v = (m.r_u32(0x53e304u32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t87: i32 = rno;
                        {
                            let _ = m.call(0x3fd2b0, &[__t87 as i64 as u64], &[]);
                        }
                    };
                }
                3i32 | 7i32 | 11i32 | 15i32 => {
                    {
                        let __a = 0x53e304u32;
                        let __v = (m.r_u32(0x53e304u32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t88: i32 = rno;
                        {
                            let _ = m.call(0x3fd2b0, &[__t88 as i64 as u64], &[]);
                        }
                    };
                }
                _ => {}
            }
        }
        m.w_u8(pArea /* classAREA::mMode */, 0u8);
        m.w_u8(pArea.wrapping_add(1 /* classAREA::mSub */), 0u8);
        m.w_i16(pArea.wrapping_add(0xa /* classAREA::mTimer */), 0i16);
        m.leave(fp);
        return;
    }
    ret = {
        let __t89: u32 = 0x55f830u32;
        let __t90: i32 = 0i32;
        (m.call(0x36e540, &[rt::sx(__t89), __t90 as i64 as u64], &[])
            .0 as i32)
    };
    {
        let __t91: u8 = 0u8;
        let __t92: u32 = (m.r_i32(0x4be320u32) as u32);
        let __t93: u32 = 0xdd3u32;
        let __t94: u32 = 0u32;
        {
            let _ = m.call(
                0x1fe3c0,
                &[__t91 as u64, rt::sx(__t92), rt::sx(__t93), rt::sx(__t94)],
                &[],
            );
        }
    };
    if ((m.r_u8(pArea /* classAREA::mMode */) as i32) == 0i32) {
        if (m.r_i32(0x4be320u32) == 0i32) {
            {
                let __t95 = pArea /* classAREA::mMode */;
                {
                    let __a = __t95;
                    let __v = ((m.r_u8(__t95) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_u8(pArea.wrapping_add(1 /* classAREA::mSub */), 0u8);
            m.w_u8(0x4be319u32, 0u8);
            m.leave(fp);
            return;
        }
        if ({
            let __t96: u32 = 0x4e8080u32;
            let __t97: u8 = 0u8;
            let __t98: u8 = 5u8;
            let __t99: u8 = 4u8;
            let __t100: u8 = 255u8;
            (m.call(
                0x1d7d60,
                &[
                    rt::sx(__t96),
                    __t97 as u64,
                    __t98 as u64,
                    __t99 as u64,
                    __t100 as u64,
                ],
                &[],
            )
            .0 as u32)
        } != 0)
        {
            {
                let __t101 = pArea /* classAREA::mMode */;
                {
                    let __a = __t101;
                    let __v = ((m.r_u8(__t101) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_u8(pArea.wrapping_add(1 /* classAREA::mSub */), 0u8);
            m.w_u8(0x4be319u32, 1u8);
            m.leave(fp);
            return;
        }
        's0: {
            let __entry: usize = match (m.r_i16(0x4be2e0u32) as i32) {
                1i32 | 5i32 | 9i32 | 13i32 => 0,
                3i32 | 7i32 | 11i32 | 15i32 => 1,
                2i32 | 4i32 | 6i32 | 8i32 | 10i32 | 12i32 | 14i32 | 16i32 => 2,
                0i32 => 3,
                _ => 4,
            };
            if __entry <= 0 {
                if ((m.r_u8(pArea.wrapping_add(1 /* classAREA::mSub */)) as i32) == 0i32) {
                    if (({
                        let __t102 = pArea.wrapping_add(0xa /* classAREA::mTimer */);
                        {
                            let __a = __t102;
                            let __v = ((m.r_i16(__t102) as i32).wrapping_add(1i32) as i16);
                            m.w_i16(__a, __v);
                        }
                        let __t103: i16 = m.r_i16(__t102);
                        __t103
                    } as i32)
                        == 20i32)
                    {
                        {
                            let __t104 = pArea.wrapping_add(1 /* classAREA::mSub */);
                            {
                                let __a = __t104;
                                let __v = ((m.r_u8(__t104) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i16(pArea.wrapping_add(0xa /* classAREA::mTimer */), 0i16);
                        {
                            let __t105: u32 = ((rt::div_s32(
                                (m.r_i16(0x4be2e0u32) as i32).wrapping_sub(1i32),
                                4i32,
                            ))
                            .wrapping_add(74i32)
                                as u32);
                            area0f5_prog_3fd950__flag_on(m, __t105)
                        };
                        {
                            let __a = 0x53e304u32;
                            let __v = (m.r_u32(0x53e304u32) & 0xffff7fffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                {
                    let __t106: i32 = rno;
                    {
                        let _ = m.call(0x3fd5d0, &[__t106 as i64 as u64], &[]);
                    }
                };
                {
                    let __t107: i32 = rno;
                    {
                        let _ = m.call(0x3fd2b0, &[__t107 as i64 as u64], &[]);
                    }
                };
                break 's0;
            }
            if __entry <= 1 {
                if ((m.r_u8(pArea.wrapping_add(1 /* classAREA::mSub */)) as i32) == 0i32) {
                    if (({
                        let __t108 = pArea.wrapping_add(0xa /* classAREA::mTimer */);
                        {
                            let __a = __t108;
                            let __v = ((m.r_i16(__t108) as i32).wrapping_add(1i32) as i16);
                            m.w_i16(__a, __v);
                        }
                        let __t109: i16 = m.r_i16(__t108);
                        __t109
                    } as i32)
                        == 50i32)
                    {
                        {
                            let __t110 = pArea.wrapping_add(1 /* classAREA::mSub */);
                            {
                                let __a = __t110;
                                let __v = ((m.r_u8(__t110) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i16(pArea.wrapping_add(0xa /* classAREA::mTimer */), 0i16);
                        {
                            let __t111: u32 = ((rt::div_s32(
                                (m.r_i16(0x4be2e0u32) as i32).wrapping_sub(3i32),
                                4i32,
                            ))
                            .wrapping_add(148i32)
                                as u32);
                            area0f5_prog_3fd950__flag_on(m, __t111)
                        };
                        {
                            let __a = 0x53e304u32;
                            let __v = (m.r_u32(0x53e304u32) & 0xffff7fffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                {
                    let __t112: i32 = rno;
                    {
                        let _ = m.call(0x3fd5d0, &[__t112 as i64 as u64], &[]);
                    }
                };
                {
                    let __t113: i32 = rno;
                    {
                        let _ = m.call(0x3fd2b0, &[__t113 as i64 as u64], &[]);
                    }
                };
                break 's0;
            }
            if __entry <= 2 {
                if !(m.r_u8(pArea.wrapping_add(1 /* classAREA::mSub */)) != 0) {
                    {
                        let __t114 = pArea.wrapping_add(1 /* classAREA::mSub */);
                        {
                            let __a = __t114;
                            let __v = ((m.r_u8(__t114) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                } else {
                    if ((m.r_u8(pArea.wrapping_add(1 /* classAREA::mSub */)) as i32) == 1i32) {
                        {
                            let __t115 = pArea.wrapping_add(1 /* classAREA::mSub */);
                            {
                                let __a = __t115;
                                let __v = ((m.r_u8(__t115) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        {
                            let __a = pArea.wrapping_add(0x10 /* classAREA::mCount */);
                            let __v = ({
                                let __t116: u32 = 0x4e7ce0u32;
                                let __t117: i32 = 1i32;
                                (m.call(0x1d3490, &[rt::sx(__t116), __t117 as i64 as u64], &[])
                                    .0 as i32)
                            } as u8);
                            m.w_u8(__a, __v);
                        }
                    } else {
                        if ((m.r_u8(pArea.wrapping_add(1 /* classAREA::mSub */)) as i32) == 2i32) {
                            if ((m.r_u8(pArea.wrapping_add(0x10 /* classAREA::mCount */)) as i32)
                                != {
                                    let __t118: u32 = 0x4e7ce0u32;
                                    let __t119: i32 = 1i32;
                                    (m.call(0x1d3420, &[rt::sx(__t118), __t119 as i64 as u64], &[])
                                        .0 as i32)
                                })
                            {
                                {
                                    let __a = 0x4b2030u32;
                                    let __v = (((m.r_u16(0x4b2030u32) as i32)
                                        | ((1i32.wrapping_shl(
                                            (rt::div_s32(
                                                (m.r_i16(0x4be2e0u32) as i32).wrapping_sub(2i32),
                                                4i32,
                                            ) as u32),
                                        ) as u16)
                                            as i32))
                                        as u16);
                                    m.w_u16(__a, __v);
                                }
                                {
                                    let __t120 = pArea.wrapping_add(1 /* classAREA::mSub */);
                                    {
                                        let __a = __t120;
                                        let __v =
                                            ((m.r_u8(__t120) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_i16(pArea.wrapping_add(0xa /* classAREA::mTimer */), 30i16);
                            }
                        } else {
                            if ((m.r_u8(pArea.wrapping_add(1 /* classAREA::mSub */)) as i32)
                                == 3i32)
                            {
                                if ((m.r_u8(pArea.wrapping_add(0x10 /* classAREA::mCount */))
                                    as i32)
                                    != {
                                        let __t121: u32 = 0x4e7ce0u32;
                                        let __t122: i32 = 1i32;
                                        (m.call(
                                            0x1d3490,
                                            &[rt::sx(__t121), __t122 as i64 as u64],
                                            &[],
                                        )
                                        .0 as i32)
                                    })
                                {
                                    if (({
                                        let __t123 =
                                            pArea.wrapping_add(0xa /* classAREA::mTimer */);
                                        {
                                            let __a = __t123;
                                            let __v = ((m.r_i16(__t123) as i32).wrapping_sub(1i32)
                                                as i16);
                                            m.w_i16(__a, __v);
                                        }
                                        let __t124: i16 = m.r_i16(__t123);
                                        __t124
                                    } as i32)
                                        == 0i32)
                                    {
                                        {
                                            let __t125 =
                                                pArea.wrapping_add(1 /* classAREA::mSub */);
                                            {
                                                let __a = __t125;
                                                let __v = ((m.r_u8(__t125) as i32)
                                                    .wrapping_add(1i32)
                                                    as u8);
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        n = rt::div_s32(
                                            (m.r_i16(0x4be2e0u32) as i32).wrapping_sub(2i32),
                                            4i32,
                                        );
                                        {
                                            let __t126: u32 = (n.wrapping_add(70i32) as u32);
                                            area0f5_prog_3fd950__flag_on(m, __t126)
                                        };
                                        if ({
                                            ptr = {
                                                let __t127: u32 = 0x4e8080u32;
                                                let __t128: u8 = 2u8;
                                                let __t129: u8 = 1u8;
                                                let __t130: u8 = (n.wrapping_add(1i32) as u8);
                                                (m.call(
                                                    0x1d7b90,
                                                    &[
                                                        rt::sx(__t127),
                                                        __t128 as u64,
                                                        __t129 as u64,
                                                        __t130 as u64,
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as u32)
                                            };
                                            let __t131: u32 = ptr;
                                            __t131
                                        } != 0)
                                        {
                                            {
                                                let __t132 = ptr.wrapping_add(
                                                    4, /* ACT_ATR_PARAM::mFlag */
                                                );
                                                {
                                                    let __a = __t132;
                                                    let __v = (((m.r_u16(__t132) as i32) & (-3i32))
                                                        as u16);
                                                    m.w_u16(__a, __v);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                {
                    let __t133: u32 = 0x8020c00u32;
                    let __t134: u32 = 0xf50u32;
                    let __t135: u32 = (fp + 0);
                    let __t136: u32 = 4u32;
                    let __t137: i8 = 0i8;
                    let __t138: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t133),
                                rt::sx(__t134),
                                rt::sx(__t135),
                                rt::sx(__t136),
                                __t137 as i64 as u64,
                                __t138 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
            if __entry <= 3 {
                if !((m.r_u32(0x4ea16cu32) & 4u32) != 0) {
                    {
                        let __a = 0x4be320u32;
                        let __v = (m.r_i32(0x4be320u32)).wrapping_sub(1i32);
                        m.w_i32(__a, __v);
                    }
                    {
                        let __a = 0x4be324u32;
                        let __v = (m.r_i32(0x4be324u32)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                    {
                        let __t139: i32 = rno;
                        {
                            let _ = m.call(0x3fd5d0, &[__t139 as i64 as u64], &[]);
                        }
                    };
                    {
                        let __t140: i32 = rno;
                        {
                            let _ = m.call(0x3fd2b0, &[__t140 as i64 as u64], &[]);
                        }
                    };
                    if (({
                        pObj = {
                            let __t141: u32 = 0x4e69e0u32;
                            let __t142: i32 = 2i32;
                            let __t143: i32 = 1i32;
                            let __t144: u32 = 4u32;
                            (m.call(
                                0x16e230,
                                &[
                                    rt::sx(__t141),
                                    __t142 as i64 as u64,
                                    __t143 as i64 as u64,
                                    rt::sx(__t144),
                                ],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t145: u32 = pObj;
                        __t145
                    } != 0)
                        && ((m.r_u64(pObj.wrapping_add(0x30 /* classOBJ_MODEL::mCondition */))
                            & 0x400000000u64)
                            != 0))
                    {
                        {
                            let __a = 0x552548u32;
                            let __v = (m.r_u32(0x552548u32) & 0xfffffffeu32);
                            m.w_u32(__a, __v);
                        }
                    }
                    if (({
                        pObj = {
                            let __t146: u32 = 0x4e69e0u32;
                            let __t147: i32 = 2i32;
                            let __t148: i32 = 1i32;
                            let __t149: u32 = 13u32;
                            (m.call(
                                0x16e230,
                                &[
                                    rt::sx(__t146),
                                    __t147 as i64 as u64,
                                    __t148 as i64 as u64,
                                    rt::sx(__t149),
                                ],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t150: u32 = pObj;
                        __t150
                    } != 0)
                        && ((m.r_u64(pObj.wrapping_add(0x30 /* classOBJ_MODEL::mCondition */))
                            & 0x400000000u64)
                            != 0))
                    {
                        {
                            let __a = 0x552548u32;
                            let __v = (m.r_u32(0x552548u32) & 0xfffffffdu32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                break 's0;
            }
        }
        if !((m.r_u32(0x4ea16cu32) & 0x40000000u32) != 0) {
            {
                let __t151: u32 = pArea;
                let __t152: i32 = 0i32;
                {
                    let _ = m.call(0x3fd7f0, &[rt::sx(__t151), __t152 as i64 as u64], &[]);
                }
            };
            {
                let __t153: u32 = pArea;
                let __t154: i32 = 1i32;
                {
                    let _ = m.call(0x3fd7f0, &[rt::sx(__t153), __t154 as i64 as u64], &[]);
                }
            };
            {
                let __t155: u32 = pArea;
                let __t156: i32 = 2i32;
                {
                    let _ = m.call(0x3fd7f0, &[rt::sx(__t155), __t156 as i64 as u64], &[]);
                }
            };
            {
                let __t157: u32 = pArea;
                let __t158: i32 = 3i32;
                {
                    let _ = m.call(0x3fd7f0, &[rt::sx(__t157), __t158 as i64 as u64], &[]);
                }
            };
        }
    } else {
        if ((m.r_u8(pArea.wrapping_add(1 /* classAREA::mSub */)) as i32) == 0i32) {
            {
                let __t159 = pArea.wrapping_add(1 /* classAREA::mSub */);
                {
                    let __a = __t159;
                    let __v = ((m.r_u8(__t159) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            if ((m.r_u8(0x4be319u32) as i32) == 1i32) {
                m.w_i8(0x55f84au32, 1i8);
            } else {
                m.w_i8(0x55f84au32, (-1i8));
            }
        } else {
            if (ret != 0) {
                if ((m.r_u8(0x4be319u32) as i32) == 1i32) {
                    {
                        let __a = 0x552656u32;
                        let __v = {
                            let __t160: u32 = 0x4fe920u32;
                            let __t161: u16 = m.r_u16(0x4be2e8u32);
                            let __t162: i32 = m.r_i32(0x4be320u32);
                            (m.call(
                                0x1fc1f0,
                                &[rt::sx(__t160), __t161 as u64, __t162 as i64 as u64],
                                &[],
                            )
                            .0 as u8)
                        };
                        m.w_u8(__a, __v);
                    }
                    m.w_i32(0x552660u32, 0i32);
                    m.w_i32(0x552664u32, 0i32);
                    let _ = {
                        let __t163: u32 = pArea;
                        let __t164: u8 = 4u8;
                        let __t165: u16 = 7u16;
                        let __t166: u8 = 37u8;
                        let __t167: u8 = 255u8;
                        (m.call(
                            0x1e6c20,
                            &[
                                rt::sx(__t163),
                                __t164 as u64,
                                __t165 as u64,
                                __t166 as u64,
                                __t167 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                } else {
                    m.w_u8(0x4be2fau32, 1u8);
                    m.w_u8(0x4be2f8u32, 13u8);
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x800u32);
                        m.w_u32(__a, __v);
                    }
                    m.w_u8(0x4be2f9u32, 5u8);
                }
            }
        }
    }
    m.leave(fp);
}

fn area0f5_prog_3fd950__pl_item_lv(m: &mut Mem<'_>, mut p: u32) -> u8 {
    let mut lv: u8 = 0u8;
    if {
        let __t1: u32 = p;
        area0f5_prog_3fd950__pl_kind_is_main(m, __t1)
    } {
        return 0u8;
    }
    if (((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32)
        == 1i32)
    {
        lv = 1u8;
    } else {
        lv = 2u8;
    }
    return lv;
}

fn area0f5_prog_3fd950__pl_kind_is_main(m: &mut Mem<'_>, mut p: u32) -> bool {
    return ((((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32)
        & 15i32)
        == 0i32)
        || (((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32)
            == 3i32));
}

fn area0f5_prog_3fd950__flag_on(m: &mut Mem<'_>, mut no: u32) {
    {
        let __a = 0x552230u32.wrapping_add((no.wrapping_shr(5u32)).wrapping_mul(4));
        let __v = (m.r_u32(0x552230u32.wrapping_add((no.wrapping_shr(5u32)).wrapping_mul(4)))
            | (1i32.wrapping_shl((no & 31u32)) as u32));
        m.w_u32(__a, __v);
    }
}

pub(super) fn run_3fd950(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0f5_prog_3fd950_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::PL_CMN_DATA, equip_wep) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::PL_CMN_DATA, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PL_CMN_DATA, kind) == 0x2);
    assert!(core::mem::offset_of!(sor_types::PL_EQIP_WEP, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PL_EQIP_WEP, kind) == 0x2);
    assert!(core::mem::offset_of!(sor_types::PL_EQIP_WEP, life) == 0x6);
};
