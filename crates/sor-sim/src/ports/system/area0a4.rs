//! Draft translations of `area0a4` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area0a4_prog` at `0x312e50` (1604 bytes), from `area0a4/312e50_area0a4_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0a4_prog_312e50(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0a4_prog_312e50_body(&mut m, pArea, rno)
}

fn area0a4_prog_312e50_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let mut pSw: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    pSw = 0x4c67e0u32;
    if (rno == 0i32) {
        let _ = {
            let __t1: u32 = 0x550100u32;
            let __t2: u32 = m.r_u32(pSw.wrapping_add(off!(classSCR, mpModel)));
            let __t3: u32 = 0x46a310u32;
            (m.call(0x2e83a0, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)], &[])
                .0 as u32)
        };
        {
            let __t4 = 0x552230u32 /* SCENARIO_WORK::mFlag */;
            {
                let __a = __t4;
                let __v = (m.r_u32(__t4) & 0xfdffffffu32);
                m.w_u32(__a, __v);
            }
        }
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                1i32 => {
                    m.w_i32(0x5558d0u32, 1i32);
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
                                (((0x4be200u32.wrapping_add(0x138 /* GAME_WORK::mPl */))
                                    .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(0x1c /* PL_KEEP::mWeapon */))
                                .wrapping_add((i as u32).wrapping_mul(8)), /* KEEP_WEAPON::id */
                                (-1i16),
                            );
                            m.w_u16(
                                ((((0x4be200u32.wrapping_add(0x138 /* GAME_WORK::mPl */))
                                    .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(0x1c /* PL_KEEP::mWeapon */))
                                .wrapping_add((i as u32).wrapping_mul(8)))
                                .wrapping_add(2 /* KEEP_WEAPON::type */),
                                0u16,
                            );
                            m.w_u16(
                                ((((0x4be200u32.wrapping_add(0x138 /* GAME_WORK::mPl */))
                                    .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(0x1c /* PL_KEEP::mWeapon */))
                                .wrapping_add((i as u32).wrapping_mul(8)))
                                .wrapping_add(6 /* KEEP_WEAPON::life */),
                                0xffffu16,
                            );
                            i = i.wrapping_add(1i32);
                        }
                        if (({
                            let __t5: u32 = (0x4be200u32
                                .wrapping_add(0x138 /* GAME_WORK::mPl */))
                            .wrapping_add((j as u32).wrapping_mul(0x88));
                            area0a4_prog_312e50__pl_item_lv(m, __t5)
                        } as i32)
                            == 1i32)
                        {
                            {
                                let __a = (((0x4be200u32.wrapping_add(0x138 /* GAME_WORK::mPl */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(0x1c /* PL_KEEP::mWeapon */)).wrapping_add(0x60) /* KEEP_WEAPON::id */;
                                let __v =
                                    m.r_i16(0x4be200u32.wrapping_add(0x35a /* GAME_WORK::m35a */));
                                m.w_i16(__a, __v);
                            }
                            m.w_u16(
                                ((((0x4be200u32.wrapping_add(0x138 /* GAME_WORK::mPl */))
                                    .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(0x1c /* PL_KEEP::mWeapon */))
                                .wrapping_add(0x60))
                                .wrapping_add(2 /* KEEP_WEAPON::type */),
                                0u16,
                            );
                            m.w_u16(
                                ((((0x4be200u32.wrapping_add(0x138 /* GAME_WORK::mPl */))
                                    .wrapping_add((j as u32).wrapping_mul(0x88)))
                                .wrapping_add(0x1c /* PL_KEEP::mWeapon */))
                                .wrapping_add(0x60))
                                .wrapping_add(6 /* KEEP_WEAPON::life */),
                                0xffffu16,
                            );
                        }
                        j = j.wrapping_add(1i32);
                    }
                    m.w_u8(0x4be200u32.wrapping_add(0xfc /* GAME_WORK::mFlag */), 0u8);
                    {
                        let __t6: u8 = 0u8;
                        let __t7: u8 = 0u8;
                        let __t8: u8 = 0u8;
                        {
                            let _ = m.call(0x1e6230, &[__t6 as u64, __t7 as u64, __t8 as u64], &[]);
                        }
                    };
                    {
                        let __t9: u32 = 0x55f830u32;
                        let __t10: u32 = 0x46a320u32;
                        let __t11: i32 = 1i32;
                        {
                            let _ = m.call(
                                0x36e950,
                                &[rt::sx(__t9), rt::sx(__t10), __t11 as i64 as u64],
                                &[],
                            );
                        }
                    };
                    if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */)) as i32)
                        < 20i32)
                    {
                        m.w_u8(
                            0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */),
                            20u8,
                        );
                        m.w_u8(
                            0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                            0u8,
                        );
                        {
                            let __t12 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                            {
                                let __a = __t12;
                                let __v = (m.r_u32(__t12) & 0xffefffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t13 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                            {
                                let __a = __t13;
                                let __v = (m.r_u32(__t13) & 0xffdfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t14 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                            {
                                let __a = __t14;
                                let __v = (m.r_u32(__t14) & 0xffbfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t15 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                            {
                                let __a = __t15;
                                let __v = (m.r_u32(__t15) & 0xff7fffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t16 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                            {
                                let __a = __t16;
                                let __v = (m.r_u32(__t16) & 0xfeffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t17 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                            {
                                let __a = __t17;
                                let __v = (m.r_u32(__t17) & 0xfdffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                    } else {
                        if (((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */))
                            as i32)
                            == 20i32)
                            && ((m.r_u8(0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */))
                                as i32)
                                < 0i32))
                        {
                            m.w_u8(
                                0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                                0u8,
                            );
                            {
                                let __t18 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t18;
                                    let __v = (m.r_u32(__t18) & 0xfdffffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                        }
                    }
                }
                3i32 => {
                    {
                        let __t19: u32 = 0x551c00u32;
                        {
                            let _ = m.call(0x2f1fa0, &[rt::sx(__t19)], &[]);
                        }
                    };
                    {
                        let __t20: u32 = 0x55f830u32;
                        let __t21: u32 = 0x46a320u32;
                        let __t22: i32 = 1i32;
                        {
                            let _ = m.call(
                                0x36e950,
                                &[rt::sx(__t20), rt::sx(__t21), __t22 as i64 as u64],
                                &[],
                            );
                        }
                    };
                }
                _ => {}
            }
        }
    } else {
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                1i32 => {
                    let _ = {
                        let __t23: u32 = 0x55f830u32;
                        let __t24: i32 = 0i32;
                        (m.call(0x36e540, &[rt::sx(__t23), __t24 as i64 as u64], &[])
                            .0 as i32)
                    };
                    if ({
                        let __t25: u32 = 0x4e7ce0u32;
                        let __t26: i32 = 1i32;
                        (m.call(0x1d3490, &[rt::sx(__t25), __t26 as i64 as u64], &[])
                            .0 as i32)
                    } == {
                        let __t27: u32 = 0x4e7ce0u32;
                        let __t28: i32 = 1i32;
                        (m.call(0x1d3340, &[rt::sx(__t27), __t28 as i64 as u64], &[])
                            .0 as i32)
                    }) {
                        if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */))
                            as i32)
                            == 20i32)
                        {
                            {
                                let __t29 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t29;
                                    let __v = (m.r_u32(__t29) | 0x100000u32);
                                    m.w_u32(__a, __v);
                                }
                            }
                        }
                        if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */))
                            as i32)
                            < 20i32)
                        {
                            m.w_u8(
                                0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */),
                                20u8,
                            );
                            m.w_u8(
                                0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                                1u8,
                            );
                            {
                                let __t30 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t30;
                                    let __v = (m.r_u32(__t30) & 0xffefffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t31 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t31;
                                    let __v = (m.r_u32(__t31) & 0xffdfffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t32 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t32;
                                    let __v = (m.r_u32(__t32) & 0xffbfffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t33 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t33;
                                    let __v = (m.r_u32(__t33) & 0xff7fffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t34 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t34;
                                    let __v = (m.r_u32(__t34) & 0xfeffffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t35 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t35;
                                    let __v = (m.r_u32(__t35) & 0xfdffffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                        } else {
                            if (((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */))
                                as i32)
                                == 20i32)
                                && ((m.r_u8(
                                    0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                                ) as i32)
                                    < 1i32))
                            {
                                m.w_u8(
                                    0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                                    1u8,
                                );
                                {
                                    let __t36 =
                                        (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                    {
                                        let __a = __t36;
                                        let __v = (m.r_u32(__t36) & 0xfdffffffu32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                        }
                        {
                            let __t37: u8 = 1u8;
                            {
                                let _ = m.call(0x229d50, &[__t37 as u64], &[]);
                            }
                        };
                        let _ = {
                            let __t38: u32 = 0x4ea0d0u32;
                            let __t39: u8 = 5u8;
                            let __t40: u16 = 164u16;
                            let __t41: u8 = 0u8;
                            let __t42: u8 = 255u8;
                            (m.call(
                                0x1e6c20,
                                &[
                                    rt::sx(__t38),
                                    __t39 as u64,
                                    __t40 as u64,
                                    __t41 as u64,
                                    __t42 as u64,
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                }
                3i32 => {
                    let _ = {
                        let __t43: u32 = 0x55f830u32;
                        let __t44: i32 = 0i32;
                        (m.call(0x36e540, &[rt::sx(__t43), __t44 as i64 as u64], &[])
                            .0 as i32)
                    };
                    if ({
                        let __t45: u32 = 0x4e7ce0u32;
                        let __t46: i32 = 1i32;
                        (m.call(0x1d3490, &[rt::sx(__t45), __t46 as i64 as u64], &[])
                            .0 as i32)
                    } == {
                        let __t47: u32 = 0x4e7ce0u32;
                        let __t48: i32 = 1i32;
                        (m.call(0x1d3340, &[rt::sx(__t47), __t48 as i64 as u64], &[])
                            .0 as i32)
                    }) {
                        let _ = {
                            let __t49: u32 = 0x4ea0d0u32;
                            let __t50: u8 = 5u8;
                            let __t51: u16 = 164u16;
                            let __t52: u8 = 0u8;
                            let __t53: u8 = 255u8;
                            (m.call(
                                0x1e6c20,
                                &[
                                    rt::sx(__t49),
                                    __t50 as u64,
                                    __t51 as u64,
                                    __t52 as u64,
                                    __t53 as u64,
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                        if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */))
                            as i32)
                            < 6i32)
                        {
                            m.w_u8(
                                0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */),
                                6u8,
                            );
                            m.w_u8(
                                0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                                0u8,
                            );
                            {
                                let __t54 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t54;
                                    let __v = (m.r_u32(__t54) & 0xffefffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t55 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t55;
                                    let __v = (m.r_u32(__t55) & 0xffdfffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t56 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t56;
                                    let __v = (m.r_u32(__t56) & 0xffbfffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t57 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t57;
                                    let __v = (m.r_u32(__t57) & 0xff7fffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t58 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t58;
                                    let __v = (m.r_u32(__t58) & 0xfeffffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            {
                                let __t59 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                {
                                    let __a = __t59;
                                    let __v = (m.r_u32(__t59) & 0xfdffffffu32);
                                    m.w_u32(__a, __v);
                                }
                            }
                        } else {
                            if (((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* SCENARIO_WORK::mStep */))
                                as i32)
                                == 6i32)
                                && ((m.r_u8(
                                    0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                                ) as i32)
                                    < 0i32))
                            {
                                m.w_u8(
                                    0x552230u32.wrapping_add(0x2d4 /* SCENARIO_WORK::mSub */),
                                    0u8,
                                );
                                {
                                    let __t60 =
                                        (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(4);
                                    {
                                        let __a = __t60;
                                        let __v = (m.r_u32(__t60) & 0xfdffffffu32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    {
        let __t61: u32 = 0x550100u32;
        {
            let _ = m.call(0x2e8280, &[rt::sx(__t61)], &[]);
        }
    };
}

fn area0a4_prog_312e50__pl_item_lv(m: &mut Mem<'_>, mut p: u32) -> u8 {
    return ((if {
        let __t1: u32 = p;
        area0a4_prog_312e50__pl_kind_is_main(m, __t1)
    } {
        0i32
    } else {
        (if (((m.r_u16(p /* PL_KEEP::mKind */) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
            1i32
        } else {
            2i32
        })
    }) as u8);
}

fn area0a4_prog_312e50__pl_kind_is_main(m: &mut Mem<'_>, mut p: u32) -> bool {
    return ((((m.r_u16(p /* PL_KEEP::mKind */) as i32).wrapping_shr(4u32) & 15i32) == 0i32)
        || (((m.r_u16(p /* PL_KEEP::mKind */) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

pub(super) fn run_312e50(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0a4_prog_312e50_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSCR, mpModel) == 0x0);
};
