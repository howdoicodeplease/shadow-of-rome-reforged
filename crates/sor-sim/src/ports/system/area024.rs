//! Draft translations of `area024` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area024_prog` at `0x37a480` (1864 bytes), from `area024/37a480_area024_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area024_prog_37a480(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area024_prog_37a480_body(&mut m, pArea, rno)
}

fn area024_prog_37a480_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let fp = m.enter(0x10);
    let mut ptr: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    m.w_f32((fp + 0), Ps2F32::from_bits(0x420c0000) /* 35.0 */);
    m.w_f32(
        (fp + 0).wrapping_add(4),
        Ps2F32::from_bits(0x41400000), /* 12.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(8),
        Ps2F32::from_bits(0xc4c16000), /* -1547.0 */
    );
    m.w_f32(
        (fp + 0).wrapping_add(0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    if (rno == 0i32) {
        if ((m.r_u8(0x4be304u32) as i32) != 3i32) {
            if ({
                ptr = {
                    let __t1: u32 = 0x4e8080u32;
                    let __t2: u8 = 9u8;
                    let __t3: u8 = 2u8;
                    let __t4: u8 = 1u8;
                    (m.call(
                        0x1d7b90,
                        &[rt::sx(__t1), __t2 as u64, __t3 as u64, __t4 as u64],
                        &[],
                    )
                    .0 as u32)
                };
                let __t5: u32 = ptr;
                __t5
            } != 0)
            {
                {
                    let __t6 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                    {
                        let __a = __t6;
                        let __v = (((m.r_u16(__t6) as i32) | 2i32) as u16);
                        m.w_u16(__a, __v);
                    }
                }
            }
        }
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                0i32 => {
                    {
                        let __t7: u32 = 0x280c00u32;
                        let __t8: u32 = 0x240u32;
                        let __t9: u32 = 0x0u32;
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
                    {
                        let __t13: u32 = 0x100c00u32;
                        let __t14: u32 = 0x24du32;
                        let __t15: u32 = (fp + 0);
                        let __t16: u32 = 0u32;
                        let __t17: i8 = 0i8;
                        let __t18: u8 = 0u8;
                        {
                            let _ = super::lcall(
                                m,
                                fp,
                                0x10,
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
                    m.w_u8(0x4b1690u32, 0u8);
                    if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32)
                        < 37i32)
                    {
                        m.w_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */), 37u8);
                        m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 1u8);
                        {
                            let __t19 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t19;
                                let __v = (m.r_u32(__t19) & 0xffefffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t20 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t20;
                                let __v = (m.r_u32(__t20) & 0xffdfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t21 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t21;
                                let __v = (m.r_u32(__t21) & 0xffbfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t22 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t22;
                                let __v = (m.r_u32(__t22) & 0xff7fffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t23 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t23;
                                let __v = (m.r_u32(__t23) & 0xfeffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t24 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t24;
                                let __v = (m.r_u32(__t24) & 0xfdffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                    } else {
                        if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32)
                            == 37i32)
                        {
                            if ((m.r_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */))
                                as i32)
                                < 1i32)
                            {
                                m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 1u8);
                                {
                                    let __t25 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                                    {
                                        let __a = __t25;
                                        let __v = (m.r_u32(__t25) & 0xfdffffffu32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                        }
                    }
                    if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32)
                        == 37i32)
                    {
                        {
                            let __t26 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t26;
                                let __v = (m.r_u32(__t26) | 0x100000u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                    {
                        let __t27: i32 = 1i32;
                        {
                            let _ = m.call(0x379910, &[__t27 as i64 as u64], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t28: u32 = 0x280c00u32;
                        let __t29: u32 = 0x240u32;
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
                2i32 => {
                    m.w_u8(0x4b1eb8u32, 0u8);
                    m.w_u8(0x4b1ebcu32, 0u8);
                    m.w_u8(0x4b1ec0u32, 0u8);
                    {
                        let __t34 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                        {
                            let __a = __t34;
                            let __v = (m.r_u32(__t34) & 0xfffffdffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                    let _ = {
                        let __t35: u8 = 0u8;
                        (m.call(0x37a170, &[__t35 as u64], &[]).0 as u8)
                    };
                    let _ = {
                        let __t36: u8 = 0u8;
                        (m.call(0x379e60, &[__t36 as u64], &[]).0 as u8)
                    };
                    let _ = {
                        let __t37: u8 = 0u8;
                        (m.call(0x379b50, &[__t37 as u64], &[]).0 as u8)
                    };
                    if ({
                        ptr = {
                            let __t38: u32 = 0x4e8080u32;
                            let __t39: u8 = 5u8;
                            let __t40: u8 = 1u8;
                            let __t41: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t38), __t39 as u64, __t40 as u64, __t41 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t42: u32 = ptr;
                        __t42
                    } != 0)
                    {
                        {
                            let __t43 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t43;
                                let __v = (((m.r_u16(__t43) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if ({
                        ptr = {
                            let __t44: u32 = 0x4e8080u32;
                            let __t45: u8 = 5u8;
                            let __t46: u8 = 2u8;
                            let __t47: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t44), __t45 as u64, __t46 as u64, __t47 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t48: u32 = ptr;
                        __t48
                    } != 0)
                    {
                        {
                            let __t49 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t49;
                                let __v = (((m.r_u16(__t49) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if ({
                        ptr = {
                            let __t50: u32 = 0x4e8080u32;
                            let __t51: u8 = 5u8;
                            let __t52: u8 = 3u8;
                            let __t53: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t50), __t51 as u64, __t52 as u64, __t53 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t54: u32 = ptr;
                        __t54
                    } != 0)
                    {
                        {
                            let __t55 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t55;
                                let __v = (((m.r_u16(__t55) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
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
                            let __t56: u32 = (0x4be200u32
                                .wrapping_add(0x138 /* BACKUP_TABLE::slots */))
                            .wrapping_add((j as u32).wrapping_mul(0x88));
                            area024_prog_37a480__pl_item_lv(m, __t56)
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
                    if (m.r_u8(0x4b1690u32) != 0) {
                        {
                            let __t57: u32 = 0x280c00u32;
                            let __t58: u32 = 0x240u32;
                            let __t59: u32 = 0x0u32;
                            let __t60: u32 = 0u32;
                            let __t61: i8 = 0i8;
                            let __t62: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t57),
                                        rt::sx(__t58),
                                        rt::sx(__t59),
                                        rt::sx(__t60),
                                        __t61 as i64 as u64,
                                        __t62 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        {
                            let __t63: u32 = 0x100c00u32;
                            let __t64: u32 = 0x24du32;
                            let __t65: u32 = (fp + 0);
                            let __t66: u32 = 0u32;
                            let __t67: i8 = 0i8;
                            let __t68: u8 = 0u8;
                            {
                                let _ = super::lcall(
                                    m,
                                    fp,
                                    0x10,
                                    0x22ba60,
                                    &[
                                        rt::sx(__t63),
                                        rt::sx(__t64),
                                        rt::sx(__t65),
                                        rt::sx(__t66),
                                        __t67 as i64 as u64,
                                        __t68 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    {
                        let __t69: i32 = 1i32;
                        {
                            let _ = m.call(0x379910, &[__t69 as i64 as u64], &[]);
                        }
                    };
                }
                5i32 => {}
                _ => {}
            }
        }
    } else {
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                0i32 => {
                    {
                        let __t70: i32 = rno;
                        {
                            let _ = m.call(0x379910, &[__t70 as i64 as u64], &[]);
                        }
                    };
                    if ({
                        let __t71: u32 = 0x4e8080u32;
                        let __t72: u8 = 0u8;
                        let __t73: u8 = 5u8;
                        let __t74: u8 = 4u8;
                        let __t75: u8 = 255u8;
                        (m.call(
                            0x1d7d60,
                            &[
                                rt::sx(__t71),
                                __t72 as u64,
                                __t73 as u64,
                                __t74 as u64,
                                __t75 as u64,
                            ],
                            &[],
                        )
                        .0 as u32)
                    } != 0)
                    {
                        m.w_i16(0x4be2e4u32, 1i16);
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __t76: u8 = 3u8;
                            {
                                let _ = m.call(0x229d50, &[__t76 as u64], &[]);
                            }
                        };
                    }
                }
                2i32 => {
                    if (m.r_u8(0x552526u32) != 0) {
                        m.w_u8(0x4be2fau32, 0u8);
                        m.w_u8(0x4be2f8u32, 8u8);
                        m.w_i16(0x555698u32, 0i16);
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x800u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __t77: u8 = 1u8;
                            {
                                let _ = m.call(0x229d50, &[__t77 as u64], &[]);
                            }
                        };
                        m.w_u8(0x4b1690u32, 1u8);
                    } else {
                        if ({
                            let __t78: u32 = 0x4e8080u32;
                            let __t79: u8 = 0u8;
                            let __t80: u8 = 5u8;
                            let __t81: u8 = 0u8;
                            let __t82: u8 = 255u8;
                            (m.call(
                                0x1d7d60,
                                &[
                                    rt::sx(__t78),
                                    __t79 as u64,
                                    __t80 as u64,
                                    __t81 as u64,
                                    __t82 as u64,
                                ],
                                &[],
                            )
                            .0 as u32)
                        } != 0)
                        {
                            {
                                let __a = 0x4ea16cu32;
                                let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                                m.w_u32(__a, __v);
                            }
                            {
                                let __t83: u8 = 1u8;
                                {
                                    let _ = m.call(0x229d50, &[__t83 as u64], &[]);
                                }
                            };
                        } else {
                            if ({
                                let __t84: u32 = 0x4e8080u32;
                                let __t85: u8 = 0u8;
                                let __t86: u8 = 5u8;
                                let __t87: u8 = 1u8;
                                let __t88: u8 = 255u8;
                                (m.call(
                                    0x1d7d60,
                                    &[
                                        rt::sx(__t84),
                                        __t85 as u64,
                                        __t86 as u64,
                                        __t87 as u64,
                                        __t88 as u64,
                                    ],
                                    &[],
                                )
                                .0 as u32)
                            } != 0)
                            {
                                m.w_u8(0x4b1eb8u32, 1u8);
                                if ({
                                    ptr = {
                                        let __t89: u32 = 0x4e8080u32;
                                        let __t90: u8 = 5u8;
                                        let __t91: u8 = 1u8;
                                        let __t92: u8 = 255u8;
                                        (m.call(
                                            0x1d7b90,
                                            &[
                                                rt::sx(__t89),
                                                __t90 as u64,
                                                __t91 as u64,
                                                __t92 as u64,
                                            ],
                                            &[],
                                        )
                                        .0 as u32)
                                    };
                                    let __t93: u32 = ptr;
                                    __t93
                                } != 0)
                                {
                                    {
                                        let __t94 =
                                            ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                        {
                                            let __a = __t94;
                                            let __v = (((m.r_u16(__t94) as i32) | 2i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                            } else {
                                if ({
                                    let __t95: u32 = 0x4e8080u32;
                                    let __t96: u8 = 0u8;
                                    let __t97: u8 = 5u8;
                                    let __t98: u8 = 2u8;
                                    let __t99: u8 = 255u8;
                                    (m.call(
                                        0x1d7d60,
                                        &[
                                            rt::sx(__t95),
                                            __t96 as u64,
                                            __t97 as u64,
                                            __t98 as u64,
                                            __t99 as u64,
                                        ],
                                        &[],
                                    )
                                    .0 as u32)
                                } != 0)
                                {
                                    m.w_u8(0x4b1ebcu32, 1u8);
                                    if ({
                                        ptr = {
                                            let __t100: u32 = 0x4e8080u32;
                                            let __t101: u8 = 5u8;
                                            let __t102: u8 = 2u8;
                                            let __t103: u8 = 255u8;
                                            (m.call(
                                                0x1d7b90,
                                                &[
                                                    rt::sx(__t100),
                                                    __t101 as u64,
                                                    __t102 as u64,
                                                    __t103 as u64,
                                                ],
                                                &[],
                                            )
                                            .0 as u32)
                                        };
                                        let __t104: u32 = ptr;
                                        __t104
                                    } != 0)
                                    {
                                        {
                                            let __t105 =
                                                ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                            {
                                                let __a = __t105;
                                                let __v =
                                                    (((m.r_u16(__t105) as i32) | 2i32) as u16);
                                                m.w_u16(__a, __v);
                                            }
                                        }
                                    }
                                } else {
                                    if ({
                                        let __t106: u32 = 0x4e8080u32;
                                        let __t107: u8 = 0u8;
                                        let __t108: u8 = 5u8;
                                        let __t109: u8 = 3u8;
                                        let __t110: u8 = 255u8;
                                        (m.call(
                                            0x1d7d60,
                                            &[
                                                rt::sx(__t106),
                                                __t107 as u64,
                                                __t108 as u64,
                                                __t109 as u64,
                                                __t110 as u64,
                                            ],
                                            &[],
                                        )
                                        .0 as u32)
                                    } != 0)
                                    {
                                        m.w_u8(0x4b1ec0u32, 1u8);
                                        if ({
                                            ptr = {
                                                let __t111: u32 = 0x4e8080u32;
                                                let __t112: u8 = 5u8;
                                                let __t113: u8 = 3u8;
                                                let __t114: u8 = 255u8;
                                                (m.call(
                                                    0x1d7b90,
                                                    &[
                                                        rt::sx(__t111),
                                                        __t112 as u64,
                                                        __t113 as u64,
                                                        __t114 as u64,
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as u32)
                                            };
                                            let __t115: u32 = ptr;
                                            __t115
                                        } != 0)
                                        {
                                            {
                                                let __t116 = ptr.wrapping_add(
                                                    4, /* ACT_ATR_PARAM::mFlag */
                                                );
                                                {
                                                    let __a = __t116;
                                                    let __v =
                                                        (((m.r_u16(__t116) as i32) | 2i32) as u16);
                                                    m.w_u16(__a, __v);
                                                }
                                            }
                                        }
                                    } else {
                                        if (m.r_u8(0x4b1eb8u32) != 0) {
                                            {
                                                let __a = 0x4b1eb8u32;
                                                let __v = {
                                                    let __t117: u8 = 1u8;
                                                    (m.call(0x37a170, &[__t117 as u64], &[]).0
                                                        as u8)
                                                };
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        if (m.r_u8(0x4b1ebcu32) != 0) {
                                            {
                                                let __a = 0x4b1ebcu32;
                                                let __v = {
                                                    let __t118: u8 = 1u8;
                                                    (m.call(0x379e60, &[__t118 as u64], &[]).0
                                                        as u8)
                                                };
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        if (m.r_u8(0x4b1ec0u32) != 0) {
                                            {
                                                let __a = 0x4b1ec0u32;
                                                let __v = {
                                                    let __t119: u8 = 1u8;
                                                    (m.call(0x379b50, &[__t119 as u64], &[]).0
                                                        as u8)
                                                };
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        {
                                            let __t120: u32 = 0x100c00u32;
                                            let __t121: u32 = 0x24du32;
                                            let __t122: u32 = (fp + 0);
                                            let __t123: u32 = 4u32;
                                            let __t124: i8 = 0i8;
                                            let __t125: u8 = 0u8;
                                            {
                                                let _ = super::lcall(
                                                    m,
                                                    fp,
                                                    0x10,
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t120),
                                                        rt::sx(__t121),
                                                        rt::sx(__t122),
                                                        rt::sx(__t123),
                                                        __t124 as i64 as u64,
                                                        __t125 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __t126: i32 = rno;
                                            {
                                                let _ =
                                                    m.call(0x379910, &[__t126 as i64 as u64], &[]);
                                            }
                                        };
                                    }
                                }
                            }
                        }
                    }
                }
                5i32 => {}
                _ => {}
            }
        }
    }
    m.leave(fp);
}

fn area024_prog_37a480__pl_item_lv(m: &mut Mem<'_>, mut p: u32) -> u8 {
    let mut lv: u8 = 0u8;
    if {
        let __t1: u32 = p;
        area024_prog_37a480__pl_kind_is_main(m, __t1)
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

fn area024_prog_37a480__pl_kind_is_main(m: &mut Mem<'_>, mut p: u32) -> bool {
    return ((((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32)
        & 15i32)
        == 0i32)
        || (((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32)
            == 3i32));
}

pub(super) fn run_37a480(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area024_prog_37a480_body(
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
