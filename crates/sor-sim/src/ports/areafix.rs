//! Area scripts the translator could not draft on its own: each keeps a few
//! constant tables as file-local `static` data, which the translator cannot
//! place. Translated by `tools/decomp2rs` from a copy of the decomp in which
//! those tables name their retail addresses (found in the ELF's data by
//! value), then checked with `tools/port-check` against the original.
//!
//! * `area050_prog` (0x27a320): the Germanic forest camp. Without it the
//!   stage never ended after "Inform the men that we are moving out"
//!   (selection 29 sets the stage-clear flag), and the camp's walls, kill
//!   floor and enemy waves were never set up.
//! * `area051_prog` (0x2b63b0): the area after it.
//!
//! Tables: area050 `rect0` 0x459700, `rect1` 0x459710, `kill_pos` 0x459720,
//! `kill_size` 0x459730; area051 `kill_pos` 0x465910, `kill_size` 0x465920.

#![allow(unused_labels, unused_assignments, dead_code, unused_mut, unused_variables, unused_parens, unused_braces, non_snake_case, clippy::all)]

use crate::gen::{off, GenPort};
use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// Verified ports.
pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x27a320,
        name: "area050_prog__FP9classAREAi",
        run: run_27a320,
    },
    GenPort {
        addr: 0x2b63b0,
        name: "area051_prog__FP9classAREAi",
        run: run_2b63b0,
    },
];

/// `area050_prog` at `0x27a320` (4676 bytes), from `area050/27a320_area050_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area050_prog_27a320(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area050_prog_27a320_body(&mut m, pArea, rno)
}

fn area050_prog_27a320_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    let mut ptr: u32 = 0u32;
    if (rno == 0i32) {
        m.w_i32(0x5558d0u32, 1i32);
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                1i32 => {
                    {
                        let __t1 = 0x552230u32 /* GAME_FLAG::mFlag */;
                        {
                            let __a = __t1;
                            let __v = (m.r_u32(__t1) | 0x2000000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __t2: i32 = rno;
                        area050_prog_27a320__bgse(m, __t2)
                    };
                    if ({
                        ptr = {
                            let __t3: u32 = 0x4e8080u32;
                            let __t4: u8 = 5u8;
                            let __t5: u8 = 0u8;
                            let __t6: u8 = 255u8;
                            (m.call(0x1d7b90, &[rt::sx(__t3), __t4 as u64, __t5 as u64, __t6 as u64], &[]).0 as u32)
                        };
                        let __t7: u32 = ptr;
                        __t7
                    } != 0) {
                        {
                            let __t8 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t8;
                                let __v = (((m.r_u16(__t8) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __t9: u32 = 0x4e7ce0u32;
                        let __t10: i32 = 1i32;
                        {
                        let _ = m.call(0x1d6cc0, &[rt::sx(__t9), __t10 as i64 as u64], &[]);
                    }
                    };
                    m.w_f32(0x523ee0u32, Ps2F32::from_bits(0x471ed73d) /* 40663.24 */);
                    m.w_f32(0x523ee0u32.wrapping_add(4), Ps2F32::from_bits(0x41200000) /* 10.0 */);
                    m.w_f32(0x523ee0u32.wrapping_add(8), Ps2F32::from_bits(0x47253257) /* 42290.34 */);
                    m.w_f32(0x523ee0u32.wrapping_add(0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
                    j = 0i32;
                    'l1: loop {
                        m.step();
                        if !((j < 4i32)) {
                            break;
                        }
                        i = 0i32;
                        'l2: loop {
                            m.step();
                            if !((i < 13i32)) {
                                break;
                            }
                            m.w_i16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add((i as u32).wrapping_mul(8))).wrapping_add(off!(PL_EQIP_WEP, id)), (-1i16));
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add((i as u32).wrapping_mul(8))).wrapping_add(off!(PL_EQIP_WEP, kind)), 0u16);
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add((i as u32).wrapping_mul(8))).wrapping_add(off!(PL_EQIP_WEP, life)), 0xffffu16);
                            i = i.wrapping_add(1i32);
                        }
                        if (({
                            let __t11: u32 = (0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88));
                            area050_prog_27a320__pl_item_lv(m, __t11)
                        } as i32) == 1i32) {
                            {
                                let __a = ((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add(0x60)).wrapping_add(off!(PL_EQIP_WEP, id));
                                let __v = m.r_i16(((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add(0x220)).wrapping_add(off!(PL_CMN_DATA, kind)));
                                m.w_i16(__a, __v);
                            }
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add(0x60)).wrapping_add(off!(PL_EQIP_WEP, kind)), 0u16);
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add(0x60)).wrapping_add(off!(PL_EQIP_WEP, life)), 0xffffu16);
                        }
                        j = j.wrapping_add(1i32);
                    }
                    m.w_u8(0x4be2fcu32, 0u8);
                    {
                        let __t12: u8 = 0u8;
                        let __t13: u8 = 0u8;
                        let __t14: u8 = 0u8;
                        {
                        let _ = m.call(0x1e6230, &[__t12 as u64, __t13 as u64, __t14 as u64], &[]);
                    }
                    };
                    {
                        let __t15: u8 = 0u8;
                        let __t16: u8 = 10u8;
                        let __t17: u8 = 115u8;
                        {
                        let _ = m.call(0x1e6230, &[__t15 as u64, __t16 as u64, __t17 as u64], &[]);
                    }
                    };
                    if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32) < 16i32) {
                        m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 0u8);
                        m.w_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */), 16u8);
                        {
                            let __t18 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t18;
                                let __v = (m.r_u32(__t18) & 0xffefffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t19 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t19;
                                let __v = (m.r_u32(__t19) & 0xffdfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t20 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t20;
                                let __v = (m.r_u32(__t20) & 0xffbfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t21 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t21;
                                let __v = (m.r_u32(__t21) & 0xff7fffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t22 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t22;
                                let __v = (m.r_u32(__t22) & 0xfeffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t23 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t23;
                                let __v = (m.r_u32(__t23) & 0xfdffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                    } else {
                        if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32) == 16i32) {
                            if ((m.r_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */)) as i32) < 0i32) {
                                m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 0u8);
                                {
                                    let __t24 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                                    {
                                        let __a = __t24;
                                        let __v = (m.r_u32(__t24) & 0xfdffffffu32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                        }
                    }
                }
                3i32 => {
                    if ({
                        ptr = {
                            let __t25: u32 = 0x4e8080u32;
                            let __t26: u8 = 5u8;
                            let __t27: u8 = 0u8;
                            let __t28: u8 = 255u8;
                            (m.call(0x1d7b90, &[rt::sx(__t25), __t26 as u64, __t27 as u64, __t28 as u64], &[]).0 as u32)
                        };
                        let __t29: u32 = ptr;
                        __t29
                    } != 0) {
                        {
                            let __t30 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t30;
                                let __v = (((m.r_u16(__t30) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __t31: i32 = 0i32;
                        let __t32: Ps2F32 = Ps2F32::from_bits(0x4715b200) /* 38322.0 */;
                        let __t33: Ps2F32 = Ps2F32::from_bits(0x4415c000) /* 599.0 */;
                        let __t34: Ps2F32 = Ps2F32::from_bits(0x471bb700) /* 39863.0 */;
                        let __t35: i16 = 0x690i16;
                        let __t36: Ps2F32 = Ps2F32::from_bits(0x43fa0000) /* 500.0 */;
                        let __t37: Ps2F32 = Ps2F32::from_bits(0x43340000) /* 180.0 */;
                        let __t38: Ps2F32 = Ps2F32::from_bits(0x41f00000) /* 30.0 */;
                        let __t39: i32 = 0i32;
                        {
                        let _ = m.call(0x2ef830, &[__t31 as i64 as u64, __t35 as i64 as u64, __t39 as i64 as u64], &[__t32, __t33, __t34, __t36, __t37, __t38]);
                    }
                    };
                    {
                        let __t40: u32 = 0x526f50u32;
                        let __t41: i32 = 1i32;
                        let __t42: i32 = (-1i32);
                        let __t43: u32 = 0x459700u32;
                        let __t44: u32 = 0x459710u32;
                        {
                        let _ = m.call(0x297900, &[rt::sx(__t40), __t41 as i64 as u64, __t42 as i64 as u64, rt::sx(__t43), rt::sx(__t44)], &[]);
                    }
                    };
                    {
                        let __t45: u32 = 0x4e7ce0u32;
                        let __t46: i32 = 2i32;
                        let __t47: i32 = (-1i32);
                        let __t48: i32 = 1i32;
                        {
                        let _ = m.call(0x1d6470, &[rt::sx(__t45), __t46 as i64 as u64, __t47 as i64 as u64, __t48 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __t49: u32 = 0x4e7ce0u32;
                        let __t50: i32 = 4i32;
                        {
                        let _ = m.call(0x1d6cc0, &[rt::sx(__t49), __t50 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __a = 0x4e7cecu32;
                        let __v = (((m.r_i8(0x4e7cecu32) as i32) | 4i32) as i8);
                        m.w_i8(__a, __v);
                    }
                    {
                        let __t51: u32 = 0x555680u32;
                        let __t52: i32 = 0i32;
                        let __t53: i32 = 8i32;
                        let __t54: i32 = 236i32;
                        let __t55: i32 = 0xda00i32;
                        let __t56: i32 = 0i32;
                        let __t57: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                        {
                        let _ = m.call(0x2f7920, &[rt::sx(__t51), __t52 as i64 as u64, __t53 as i64 as u64, __t54 as i64 as u64, __t55 as i64 as u64, __t56 as i64 as u64], &[__t57]);
                    }
                    };
                    if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32) == 16i32) {
                        {
                            let __t58 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t58;
                                let __v = (m.r_u32(__t58) | 0x100000u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                    if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32) < 16i32) {
                        m.w_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */), 16u8);
                        m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 1u8);
                        {
                            let __t59 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t59;
                                let __v = (m.r_u32(__t59) & 0xffefffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t60 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t60;
                                let __v = (m.r_u32(__t60) & 0xffdfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t61 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t61;
                                let __v = (m.r_u32(__t61) & 0xffbfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t62 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t62;
                                let __v = (m.r_u32(__t62) & 0xff7fffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t63 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t63;
                                let __v = (m.r_u32(__t63) & 0xfeffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t64 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t64;
                                let __v = (m.r_u32(__t64) & 0xfdffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                    } else {
                        if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32) == 16i32) {
                            if ((m.r_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */)) as i32) <= 0i32) {
                                m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 1u8);
                                {
                                    let __t65 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                                    {
                                        let __a = __t65;
                                        let __v = (m.r_u32(__t65) & 0xfdffffffu32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                        }
                    }
                    {
                        let __t66: i32 = rno;
                        area050_prog_27a320__bgse(m, __t66)
                    };
                    {
                        let __t67: u32 = 0x459720u32;
                        let __t68: u32 = 0x459730u32;
                        let __t69: i32 = 0i32;
                        {
                        let _ = m.call(0x3d1af0, &[rt::sx(__t67), rt::sx(__t68), __t69 as i64 as u64], &[]);
                    }
                    };
                }
                5i32 => {
                    {
                        let __t70: i32 = 0i32;
                        let __t71: Ps2F32 = Ps2F32::from_bits(0x47167300) /* 38515.0 */;
                        let __t72: Ps2F32 = Ps2F32::from_bits(0x4401c000) /* 519.0 */;
                        let __t73: Ps2F32 = Ps2F32::from_bits(0x471adc00) /* 39644.0 */;
                        let __t74: i16 = 0x590i16;
                        let __t75: Ps2F32 = Ps2F32::from_bits(0x43fa0000) /* 500.0 */;
                        let __t76: Ps2F32 = Ps2F32::from_bits(0x43340000) /* 180.0 */;
                        let __t77: Ps2F32 = Ps2F32::from_bits(0x41f00000) /* 30.0 */;
                        let __t78: i32 = 0i32;
                        {
                        let _ = m.call(0x2ef830, &[__t70 as i64 as u64, __t74 as i64 as u64, __t78 as i64 as u64], &[__t71, __t72, __t73, __t75, __t76, __t77]);
                    }
                    };
                    if ({
                        ptr = {
                            let __t79: u32 = 0x4e8080u32;
                            let __t80: u8 = 5u8;
                            let __t81: u8 = 0u8;
                            let __t82: u8 = 255u8;
                            (m.call(0x1d7b90, &[rt::sx(__t79), __t80 as u64, __t81 as u64, __t82 as u64], &[]).0 as u32)
                        };
                        let __t83: u32 = ptr;
                        __t83
                    } != 0) {
                        {
                            let __t84 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t84;
                                let __v = (((m.r_u16(__t84) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __t85: u32 = 0x4e7ce0u32;
                        let __t86: i32 = 3i32;
                        {
                        let _ = m.call(0x1d6cc0, &[rt::sx(__t85), __t86 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __t87: i32 = rno;
                        area050_prog_27a320__bgse(m, __t87)
                    };
                }
                _ => {}
            }
        }
    } else {
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                1i32 => {
                    {
                        let __t88: u32 = 0x10b00u32;
                        let __t89: u32 = 80u32;
                        let __t90: u32 = 0x523ee0u32;
                        let __t91: u32 = 4u32;
                        let __t92: i8 = 0i8;
                        let __t93: u8 = 0u8;
                        {
                        let _ = m.call(0x22ba60, &[rt::sx(__t88), rt::sx(__t89), rt::sx(__t90), rt::sx(__t91), __t92 as i64 as u64, __t93 as u64], &[]);
                    }
                    };
                    if ((m.r_i16(0x4f573eu32) as i32) == 29i32) {
                        {
                            let __t94: u32 = 0x504cc0u32;
                            let __t95: u32 = 0x10b00u32;
                            let __t96: u32 = 0x503u32;
                            {
                            let _ = m.call(0x229210, &[rt::sx(__t94), rt::sx(__t95), rt::sx(__t96)], &[]);
                        }
                        };
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __t97: i32 = rno;
                        area050_prog_27a320__bgse(m, __t97)
                    };
                }
                3i32 => {
                    if !(m.r_u8(pArea /* classAREA::m0 */) != 0) {
                        {
                            let __t98 = pArea /* classAREA::m0 */;
                            {
                                let __a = __t98;
                                let __v = ((m.r_u8(__t98) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i16(pArea.wrapping_add(0xa /* classAREA::mA */), 3i16);
                    } else {
                        if ((m.r_i16(pArea.wrapping_add(0xa /* classAREA::mA */)) as i32) != 0i32) {
                            if (({
                                let __t99 = pArea.wrapping_add(0xa /* classAREA::mA */);
                                {
                                    let __a = __t99;
                                    let __v = ((m.r_i16(__t99) as i32).wrapping_sub(1i32) as i16);
                                    m.w_i16(__a, __v);
                                }
                                let __t100: i16 = m.r_i16(__t99);
                                __t100
                            } as i32) == 0i32) {
                                let _ = {
                                    let __t101: u32 = 0x4f0830u32;
                                    let __t102: i16 = 35i16;
                                    let __t103: u8 = 255u8;
                                    let __t104: u32 = 0u32;
                                    (m.call(0x218760, &[rt::sx(__t101), __t102 as i64 as u64, __t103 as u64, rt::sx(__t104)], &[]).0 as i32)
                                };
                            }
                        }
                    }
                    if ({
                        let __t105: u32 = 0x4e7ce0u32;
                        let __t106: i32 = 1i32;
                        (m.call(0x1d3490, &[rt::sx(__t105), __t106 as i64 as u64], &[]).0 as i32)
                    } == {
                        let __t107: u32 = 0x4e7ce0u32;
                        let __t108: i32 = 1i32;
                        (m.call(0x1d3340, &[rt::sx(__t107), __t108 as i64 as u64], &[]).0 as i32)
                    }) {
                        m.w_u8(0x4be2f5u32, 0u8);
                        m.w_i16(0x4be2eau32, 80i16);
                        m.w_i16(0x4be2e4u32, 6i16);
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __t109: i32 = rno;
                        area050_prog_27a320__bgse(m, __t109)
                    };
                }
                5i32 => {
                    if !(m.r_u8(pArea /* classAREA::m0 */) != 0) {
                        if ({
                            let __t110: u32 = 0x551c00u32;
                            let __t112: u8 = {
                            let __t111: u32 = 0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */);
                            area050_prog_27a320__pl_item_lv(m, __t111)
                        };
                            let __t113: u32 = 16u32;
                            (m.call(0x219f30, &[rt::sx(__t110), __t112 as u64, rt::sx(__t113)], &[]).0 as i32)
                        } != 0) {
                            {
                                let __t114 = pArea /* classAREA::m0 */;
                                {
                                    let __a = __t114;
                                    let __v = ((m.r_u8(__t114) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_i16(pArea.wrapping_add(8 /* classAREA::m8 */), 30i16);
                        }
                    } else {
                        if ((m.r_i16(0x4f5742u32) as i32) == 0i32) {
                            {
                                let __a = 0x4ea16cu32;
                                let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                    {
                        let __t115: i32 = rno;
                        area050_prog_27a320__bgse(m, __t115)
                    };
                }
                _ => {}
            }
        }
    }
}

fn area050_prog_27a320__pl_item_lv(m: &mut Mem<'_>, mut p: u32) -> u8 {
    let mut lv: u8 = 0u8;
    if {
        let __t1: u32 = p;
        area050_prog_27a320__pl_kind_is_main(m, __t1)
    } {
        return 0u8;
    }
    if (((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
        lv = 1u8;
    } else {
        lv = 2u8;
    }
    return lv;
}

fn area050_prog_27a320__pl_kind_is_main(m: &mut Mem<'_>, mut p: u32) -> bool {
    return ((((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32) == 0i32) || (((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

fn area050_prog_27a320__bgse(m: &mut Mem<'_>, mut rno: i32) {
    let fp = m.enter(0x20);
    if (m.r_i32(0x4b1cd4u32) == 0i32) {
        {
            let __t1: u32 = 0x40c00u32;
            let __t2: u32 = 0x501u32;
            let __t3: u32 = 0x0u32;
            let __t4: u32 = 0u32;
            let __t5: i8 = 0i8;
            let __t6: u8 = 0u8;
            {
            let _ = m.call(0x22ba60, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), rt::sx(__t4), __t5 as i64 as u64, __t6 as u64], &[]);
        }
        };
        m.w_i32(0x4b1cd4u32, 0x12ci32);
    } else {
        {
            let __t7: u32 = 0x40c00u32;
            let __t8: u32 = 0x501u32;
            let __t9: u32 = 0x0u32;
            let __t10: u32 = 4u32;
            let __t11: i8 = 0i8;
            let __t12: u8 = 0u8;
            {
            let _ = m.call(0x22ba60, &[rt::sx(__t7), rt::sx(__t8), rt::sx(__t9), rt::sx(__t10), __t11 as i64 as u64, __t12 as u64], &[]);
        }
        };
    }
    {
        let __a = 0x4b1cd4u32;
        let __v = (m.r_i32(0x4b1cd4u32)).wrapping_sub(1i32);
        m.w_i32(__a, __v);
    }
    if (m.r_i32(0x4b1cd8u32) == 0i32) {
        {
            let __t13: u32 = 0x60c00u32;
            let __t14: u32 = 0x500u32;
            let __t15: u32 = 0x0u32;
            let __t16: u32 = 0u32;
            let __t17: i8 = 0i8;
            let __t18: u8 = 0u8;
            {
            let _ = m.call(0x22ba60, &[rt::sx(__t13), rt::sx(__t14), rt::sx(__t15), rt::sx(__t16), __t17 as i64 as u64, __t18 as u64], &[]);
        }
        };
        m.w_i32(0x4b1cd8u32, 0x258i32);
    } else {
        {
            let __t19: u32 = 0x60c00u32;
            let __t20: u32 = 0x500u32;
            let __t21: u32 = 0x0u32;
            let __t22: u32 = 4u32;
            let __t23: i8 = 0i8;
            let __t24: u8 = 0u8;
            {
            let _ = m.call(0x22ba60, &[rt::sx(__t19), rt::sx(__t20), rt::sx(__t21), rt::sx(__t22), __t23 as i64 as u64, __t24 as u64], &[]);
        }
        };
    }
    {
        let __a = 0x4b1cd8u32;
        let __v = (m.r_i32(0x4b1cd8u32)).wrapping_sub(1i32);
        m.w_i32(__a, __v);
    }
    {
        for __i in 0..16u32 {
            m.w_u8((fp + 0) + __i, 0);
        }
        m.w_f32(((fp + 0) + 0), Ps2F32::from_bits(0x4724a700) /* 42151.0 */);
        m.w_f32(((fp + 0) + 4), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        m.w_f32(((fp + 0) + 8), Ps2F32::from_bits(0x471ecd00) /* 40653.0 */);
        m.w_f32(((fp + 0) + 0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
        's0: {
            match rno {
                0i32 => {
                    {
                        let __t25: u32 = 0x90c00u32;
                        let __t26: u32 = 0x502u32;
                        let __t27: u32 = (fp + 0);
                        let __t28: u32 = 0u32;
                        let __t29: i8 = 0i8;
                        let __t30: u8 = 0u8;
                        {
                        let _ = m.call(0x22ba60, &[rt::sx(__t25), rt::sx(__t26), rt::sx(__t27), rt::sx(__t28), __t29 as i64 as u64, __t30 as u64], &[]);
                    }
                    };
                }
                1i32 => {
                    {
                        let __t31: u32 = 0x90c00u32;
                        let __t32: u32 = 0x502u32;
                        let __t33: u32 = (fp + 0);
                        let __t34: u32 = 4u32;
                        let __t35: i8 = 0i8;
                        let __t36: u8 = 0u8;
                        {
                        let _ = m.call(0x22ba60, &[rt::sx(__t31), rt::sx(__t32), rt::sx(__t33), rt::sx(__t34), __t35 as i64 as u64, __t36 as u64], &[]);
                    }
                    };
                }
                _ => {}
            }
        }
    }
    {
        for __i in 0..16u32 {
            m.w_u8((fp + 0x10) + __i, 0);
        }
        m.w_f32(((fp + 0x10) + 0), Ps2F32::from_bits(0x471ed800) /* 40664.0 */);
        m.w_f32(((fp + 0x10) + 4), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        m.w_f32(((fp + 0x10) + 8), Ps2F32::from_bits(0x47255b00) /* 42331.0 */);
        m.w_f32(((fp + 0x10) + 0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
        's0: {
            match rno {
                0i32 => {
                    {
                        let __t37: u32 = 0x100c00u32;
                        let __t38: u32 = 0x503u32;
                        let __t39: u32 = (fp + 0x10);
                        let __t40: u32 = 0u32;
                        let __t41: i8 = 0i8;
                        let __t42: u8 = 0u8;
                        {
                        let _ = m.call(0x22ba60, &[rt::sx(__t37), rt::sx(__t38), rt::sx(__t39), rt::sx(__t40), __t41 as i64 as u64, __t42 as u64], &[]);
                    }
                    };
                }
                1i32 => {
                    {
                        let __t43: u32 = 0x100c00u32;
                        let __t44: u32 = 0x503u32;
                        let __t45: u32 = (fp + 0x10);
                        let __t46: u32 = 4u32;
                        let __t47: i8 = 0i8;
                        let __t48: u8 = 0u8;
                        {
                        let _ = m.call(0x22ba60, &[rt::sx(__t43), rt::sx(__t44), rt::sx(__t45), rt::sx(__t46), __t47 as i64 as u64, __t48 as u64], &[]);
                    }
                    };
                }
                _ => {}
            }
        }
    }
    m.leave(fp);
}

fn run_27a320(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area050_prog_27a320_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i32);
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


/// `area051_prog` at `0x2b63b0` (3488 bytes), from `area051/2b63b0_area051_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area051_prog_2b63b0(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area051_prog_2b63b0_body(&mut m, pArea, rno)
}

fn area051_prog_2b63b0_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let fp = m.enter(8);
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    let mut ptr: u32 = 0u32;
    let mut x: Ps2F32 = Ps2F32::ZERO;
    let mut y: Ps2F32 = Ps2F32::ZERO;
    let mut z: Ps2F32 = Ps2F32::ZERO;
    let mut time: u16 = 0u16;
    let mut no: u16 = 0u16;
    let mut pTbl: u32 = 0u32;
    let mut flag: u16 = 0u16;
    if (rno == 0i32) {
        m.w_i32(0x5558d0u32, 1i32);
        {
            let __t1: u32 = 0x465910u32;
            let __t2: u32 = 0x465920u32;
            let __t3: i32 = 0i32;
            {
            let _ = m.call(0x3d1af0, &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64], &[]);
        }
        };
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                2i32 => {
                    j = 0i32;
                    'l1: loop {
                        m.step();
                        if !((j < 4i32)) {
                            break;
                        }
                        i = 0i32;
                        'l2: loop {
                            m.step();
                            if !((i < 13i32)) {
                                break;
                            }
                            m.w_i16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add((i as u32).wrapping_mul(8))).wrapping_add(off!(PL_EQIP_WEP, id)), (-1i16));
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add((i as u32).wrapping_mul(8))).wrapping_add(off!(PL_EQIP_WEP, kind)), 0u16);
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add((i as u32).wrapping_mul(8))).wrapping_add(off!(PL_EQIP_WEP, life)), 0xffffu16);
                            i = i.wrapping_add(1i32);
                        }
                        if (({
                            let __t4: u32 = (0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88));
                            area051_prog_2b63b0__pl_item_lv(m, __t4)
                        } as i32) == 1i32) {
                            {
                                let __a = ((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add(0x60)).wrapping_add(off!(PL_EQIP_WEP, id));
                                let __v = m.r_i16(((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add(0x220)).wrapping_add(off!(PL_CMN_DATA, kind)));
                                m.w_i16(__a, __v);
                            }
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add(0x60)).wrapping_add(off!(PL_EQIP_WEP, kind)), 0u16);
                            m.w_u16(((((0x4be200u32.wrapping_add(0x138 /* BACKUP_TABLE::slots */)).wrapping_add((j as u32).wrapping_mul(0x88))).wrapping_add(off!(PL_CMN_DATA, equip_wep))).wrapping_add(0x60)).wrapping_add(off!(PL_EQIP_WEP, life)), 0xffffu16);
                        }
                        j = j.wrapping_add(1i32);
                    }
                    m.w_u8(0x4be2fcu32, 0u8);
                    {
                        let __t5: u8 = 0u8;
                        let __t6: u8 = 0u8;
                        let __t7: u8 = 0u8;
                        {
                        let _ = m.call(0x1e6230, &[__t5 as u64, __t6 as u64, __t7 as u64], &[]);
                    }
                    };
                    {
                        let __t8: u8 = 0u8;
                        let __t9: u8 = 10u8;
                        let __t10: u8 = 115u8;
                        {
                        let _ = m.call(0x1e6230, &[__t8 as u64, __t9 as u64, __t10 as u64], &[]);
                    }
                    };
                    {
                        let __t11: u32 = 0x4e7ce0u32;
                        let __t12: i32 = 1i32;
                        let __t13: i32 = (-1i32);
                        let __t14: i32 = 1i32;
                        {
                        let _ = m.call(0x1d6470, &[rt::sx(__t11), __t12 as i64 as u64, __t13 as i64 as u64, __t14 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __t15: u32 = 0u32;
                        area051_prog_2b63b0__water_se(m, __t15)
                    };
                    {
                        let __t16: i32 = 2i32;
                        let __t17: Ps2F32 = Ps2F32::from_bits(0x4653b800) /* 13550.0 */;
                        let __t18: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                        let __t19: Ps2F32 = Ps2F32::from_bits(0x46921800) /* 18700.0 */;
                        let __t20: i16 = 0x100i16;
                        let __t21: Ps2F32 = Ps2F32::from_bits(0x43480000) /* 200.0 */;
                        let __t22: Ps2F32 = Ps2F32::from_bits(0x447a0000) /* 1000.0 */;
                        let __t23: Ps2F32 = Ps2F32::from_bits(0x42480000) /* 50.0 */;
                        let __t24: i32 = 162i32;
                        {
                        let _ = m.call(0x2ef830, &[__t16 as i64 as u64, __t20 as i64 as u64, __t24 as i64 as u64], &[__t17, __t18, __t19, __t21, __t22, __t23]);
                    }
                    };
                    {
                        let __t25: u8 = 1u8;
                        area051_prog_2b63b0__route_set(m, __t25)
                    };
                    if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32) < 18i32) {
                        m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 0u8);
                        m.w_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */), 18u8);
                        {
                            let __t26 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t26;
                                let __v = (m.r_u32(__t26) & 0xffefffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t27 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t27;
                                let __v = (m.r_u32(__t27) & 0xffdfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t28 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t28;
                                let __v = (m.r_u32(__t28) & 0xffbfffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t29 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t29;
                                let __v = (m.r_u32(__t29) & 0xff7fffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t30 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t30;
                                let __v = (m.r_u32(__t30) & 0xfeffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t31 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                            {
                                let __a = __t31;
                                let __v = (m.r_u32(__t31) & 0xfdffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                    } else {
                        if ((m.r_u8(0x552230u32.wrapping_add(0x2d5 /* GAME_FLAG::m2d5 */)) as i32) == 18i32) {
                            if ((m.r_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */)) as i32) < 0i32) {
                                m.w_u8(0x552230u32.wrapping_add(0x2d4 /* GAME_FLAG::m2d4 */), 0u8);
                                {
                                    let __t32 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                                    {
                                        let __a = __t32;
                                        let __v = (m.r_u32(__t32) & 0xfdffffffu32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                        }
                    }
                    {
                        let __t33: i32 = rno;
                        {
                        let _ = m.call(0x2b61b0, &[__t33 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __t34: i32 = rno;
                        area051_prog_2b63b0__bgse(m, __t34)
                    };
                }
                3i32 => {
                }
                4i32 => {
                    if ({
                        ptr = {
                            let __t35: u32 = 0x4e8080u32;
                            let __t36: u8 = 9u8;
                            let __t37: u8 = 2u8;
                            let __t38: u8 = 1u8;
                            (m.call(0x1d7b90, &[rt::sx(__t35), __t36 as u64, __t37 as u64, __t38 as u64], &[]).0 as u32)
                        };
                        let __t39: u32 = ptr;
                        __t39
                    } != 0) {
                        {
                            let __t40 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t40;
                                let __v = (((m.r_u16(__t40) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if ({
                        ptr = {
                            let __t41: u32 = 0x4e8080u32;
                            let __t42: u8 = 9u8;
                            let __t43: u8 = 2u8;
                            let __t44: u8 = 2u8;
                            (m.call(0x1d7b90, &[rt::sx(__t41), __t42 as u64, __t43 as u64, __t44 as u64], &[]).0 as u32)
                        };
                        let __t45: u32 = ptr;
                        __t45
                    } != 0) {
                        {
                            let __t46 = ptr.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t46;
                                let __v = (((m.r_u16(__t46) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __t47: u32 = 0x4e7ce0u32;
                        let __t48: i32 = 2i32;
                        let __t49: i32 = (-1i32);
                        let __t50: i32 = 1i32;
                        {
                        let _ = m.call(0x1d6470, &[rt::sx(__t47), __t48 as i64 as u64, __t49 as i64 as u64, __t50 as i64 as u64], &[]);
                    }
                    };
                    m.w_i16(pArea.wrapping_add(8 /* classAREA::m8 */), 45i16);
                    {
                        let __t51: u32 = 0u32;
                        area051_prog_2b63b0__water_se(m, __t51)
                    };
                    {
                        let __t52: i32 = rno;
                        {
                        let _ = m.call(0x2b61b0, &[__t52 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __t53: i32 = rno;
                        area051_prog_2b63b0__bgse(m, __t53)
                    };
                }
                _ => {}
            }
        }
    } else {
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                2i32 => {
                    's1: {
                        match (m.r_u8(0x4ea0d0u32) as i32) {
                            0i32 => {
                                if ({
                                    let __t54: u32 = 0x4e8080u32;
                                    let __t55: u8 = 0u8;
                                    let __t56: u8 = 5u8;
                                    let __t57: u8 = 1u8;
                                    let __t58: u8 = 255u8;
                                    (m.call(0x1d7d60, &[rt::sx(__t54), __t55 as u64, __t56 as u64, __t57 as u64, __t58 as u64], &[]).0 as u32)
                                } != 0) {
                                    let _ = {
                                        let __t59: u32 = 0x4f0830u32;
                                        let __t60: i16 = 15i16;
                                        let __t61: u8 = ((if (m.r_u8(0x55140fu32) != 0) { 4i32 } else { 1i32 }) as u8);
                                        let __t62: u32 = 0u32;
                                        (m.call(0x218a80, &[rt::sx(__t59), __t60 as i64 as u64, __t61 as u64, rt::sx(__t62)], &[]).0 as i32)
                                    };
                                }
                                if ({
                                    let __t63: u32 = 0x4e7ce0u32;
                                    let __t64: i32 = 1i32;
                                    (m.call(0x1d3420, &[rt::sx(__t63), __t64 as i64 as u64], &[]).0 as i32)
                                } == {
                                    let __t65: u32 = 0x4e7ce0u32;
                                    let __t66: i32 = 1i32;
                                    (m.call(0x1d3340, &[rt::sx(__t65), __t66 as i64 as u64], &[]).0 as i32)
                                }) {
                                    if ({
                                        ptr = {
                                            let __t67: u32 = 0x4e8080u32;
                                            let __t68: u8 = 5u8;
                                            let __t69: u8 = 1u8;
                                            let __t70: u8 = 255u8;
                                            (m.call(0x1d7b90, &[rt::sx(__t67), __t68 as u64, __t69 as u64, __t70 as u64], &[]).0 as u32)
                                        };
                                        let __t71: u32 = ptr;
                                        __t71
                                    } != 0) {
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
                                        let __t73 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(0x14);
                                        {
                                            let __a = __t73;
                                            let __v = (m.r_u32(__t73) | 4u32);
                                            m.w_u32(__a, __v);
                                        }
                                    }
                                    {
                                        let __t74: u32 = 0x4e7ce0u32;
                                        let __t75: i32 = 3i32;
                                        {
                                        let _ = m.call(0x1d6cc0, &[rt::sx(__t74), __t75 as i64 as u64], &[]);
                                    }
                                    };
                                    {
                                        let __t76: u8 = 0u8;
                                        area051_prog_2b63b0__route_set(m, __t76)
                                    };
                                    {
                                        let __a = 0x4ea0d0u32;
                                        let __v = ((m.r_u8(0x4ea0d0u32) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            }
                            1i32 => {
                                if ({
                                    let __t77: u32 = 0x4e8080u32;
                                    let __t78: u8 = 0u8;
                                    let __t79: u8 = 5u8;
                                    let __t80: u8 = 0u8;
                                    let __t81: u8 = 255u8;
                                    (m.call(0x1d7d60, &[rt::sx(__t77), __t78 as u64, __t79 as u64, __t80 as u64, __t81 as u64], &[]).0 as u32)
                                } != 0) {
                                    {
                                        let __t82: u32 = 0x2050c00u32;
                                        let __t83: u32 = 0x515u32;
                                        {
                                        let _ = m.call(0x22acf0, &[rt::sx(__t82), rt::sx(__t83)], &[]);
                                    }
                                    };
                                    {
                                        let __a = 0x4ea0d0u32;
                                        let __v = ((m.r_u8(0x4ea0d0u32) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                    m.w_i16(0x4be2ecu32, 81i16);
                                    m.w_u8(0x4be2f6u32, 2u8);
                                    m.w_i16(0x4be2e6u32, 4i16);
                                    {
                                        let __a = 0x4ea16cu32;
                                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    {
                        let __t84: u32 = 4u32;
                        area051_prog_2b63b0__water_se(m, __t84)
                    };
                    {
                        let __t85: i32 = rno;
                        {
                        let _ = m.call(0x2b61b0, &[__t85 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __t86: i32 = rno;
                        area051_prog_2b63b0__bgse(m, __t86)
                    };
                }
                4i32 => {
                    if ((m.r_u8(pArea /* classAREA::m0 */) as i32) == 0i32) {
                        if (({
                            let __t87 = pArea.wrapping_add(8 /* classAREA::m8 */);
                            {
                                let __a = __t87;
                                let __v = ((m.r_i16(__t87) as i32).wrapping_sub(1i32) as i16);
                                m.w_i16(__a, __v);
                            }
                            let __t88: i16 = m.r_i16(__t87);
                            __t88
                        } as i32) == 0i32) {
                            if !((m.r_u32((0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4)) & 0x8000u32) != 0) {
                                let _ = {
                                    let __t89: u32 = 0x4f0830u32;
                                    let __t90: i16 = 6i16;
                                    let __t91: u8 = 255u8;
                                    let __t92: u32 = 0u32;
                                    (m.call(0x218760, &[rt::sx(__t89), __t90 as i64 as u64, __t91 as u64, rt::sx(__t92)], &[]).0 as i32)
                                };
                                {
                                    let __t93 = (0x552230u32 /* GAME_FLAG::mFlag */).wrapping_add(4);
                                    {
                                        let __a = __t93;
                                        let __v = (m.r_u32(__t93) | 0x8000u32);
                                        m.w_u32(__a, __v);
                                    }
                                }
                            }
                            {
                                let __t94 = pArea /* classAREA::m0 */;
                                {
                                    let __a = __t94;
                                    let __v = ((m.r_u8(__t94) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    }
                    {
                        let __t95: u32 = 4u32;
                        area051_prog_2b63b0__water_se(m, __t95)
                    };
                    {
                        let __t96: i32 = rno;
                        {
                        let _ = m.call(0x2b61b0, &[__t96 as i64 as u64], &[]);
                    }
                    };
                    {
                        let __t97: i32 = rno;
                        area051_prog_2b63b0__bgse(m, __t97)
                    };
                }
                _ => {}
            }
        }
    }
    {
        m.w_u32((fp + 0), 0x4c45d0u32);
        m.w_u32((fp + 0).wrapping_add(4), 0x4c67f0u32);
        time = (((m.r_i16(0x4c8b62u32) as i32) & 0xfffi32) as u16);
        x = { let __a = (m.r_u32(0x4e6e60u32)).wrapping_add(0x90 /* PL_POS_WORK::pos */); m.r_f32(__a) };
        y = { let __a = ((m.r_u32(0x4e6e60u32)).wrapping_add(0x90 /* PL_POS_WORK::pos */)).wrapping_add(4); m.r_f32(__a) };
        z = { let __a = ((m.r_u32(0x4e6e60u32)).wrapping_add(0x90 /* PL_POS_WORK::pos */)).wrapping_add(8); m.r_f32(__a) };
        {
            let __t98: u32 = m.r_u32((fp + 0));
            {
            let _ = m.call(0x221b00, &[rt::sx(__t98)], &[]);
        }
        };
        {
            let __t99: u32 = m.r_u32((fp + 0).wrapping_add(4));
            {
            let _ = m.call(0x221b00, &[rt::sx(__t99)], &[]);
        }
        };
        pTbl = 0x465670u32;
        no = 0u16;
        'l0: loop {
            m.step();
            if !(((no as i32) < 56i32)) {
                break;
            }
            'c0: {
                flag = (((m.r_u16(pTbl.wrapping_add(2 /* PARTS_TBL::flag */)) as i32) & 0x3f00i32) as u16);
                if ((((flag as i32) & 0x100i32) != 0) && !(z.ps2_le(m.r_f32(pTbl.wrapping_add(8 /* PARTS_TBL::val */))))) {
                    break 'c0;
                }
                if ((((flag as i32) & 0x200i32) != 0) && z.ps2_lt(m.r_f32(pTbl.wrapping_add(8 /* PARTS_TBL::val */)))) {
                    break 'c0;
                }
                if ((((flag as i32) & 0x400i32) != 0) && !(y.ps2_le(m.r_f32(pTbl.wrapping_add(8 /* PARTS_TBL::val */))))) {
                    break 'c0;
                }
                if ((((flag as i32) & 0x800i32) != 0) && y.ps2_lt(m.r_f32(pTbl.wrapping_add(8 /* PARTS_TBL::val */)))) {
                    break 'c0;
                }
                if ((((flag as i32) & 0x1000i32) != 0) && !(x.ps2_le(m.r_f32(pTbl.wrapping_add(8 /* PARTS_TBL::val */))))) {
                    break 'c0;
                }
                if ((((flag as i32) & 0x2000i32) != 0) && x.ps2_lt(m.r_f32(pTbl.wrapping_add(8 /* PARTS_TBL::val */)))) {
                    break 'c0;
                }
                if (((m.r_u16(pTbl.wrapping_add(2 /* PARTS_TBL::flag */)) as i32) & 3i32) == 1i32) {
                    if ((time as i32) < (m.r_u16(pTbl.wrapping_add(4 /* PARTS_TBL::min */)) as i32)) {
                        break 'c0;
                    }
                    if ((m.r_u16(pTbl.wrapping_add(6 /* PARTS_TBL::max */)) as i32) < (time as i32)) {
                        break 'c0;
                    }
                } else {
                    if (((m.r_u16(pTbl.wrapping_add(2 /* PARTS_TBL::flag */)) as i32) & 3i32) == 2i32) {
                        if (((m.r_u16(pTbl.wrapping_add(4 /* PARTS_TBL::min */)) as i32) < (time as i32)) && ((time as i32) < (m.r_u16(pTbl.wrapping_add(6 /* PARTS_TBL::max */)) as i32))) {
                            break 'c0;
                        }
                    }
                }
                {
                    let __t100: u32 = { let __a = (fp + 0).wrapping_add((m.r_u8(pTbl /* PARTS_TBL::model */) as u32).wrapping_mul(4)); m.r_u32(__a) };
                    let __t101: i32 = (m.r_u8(pTbl.wrapping_add(1 /* PARTS_TBL::parts */)) as i32);
                    {
                    let _ = m.call(0x221b10, &[rt::sx(__t100), __t101 as i64 as u64], &[]);
                }
                };
            }
            no = ((no as i32).wrapping_add(1i32) as u16);
            pTbl = pTbl.wrapping_add(0xc);
        }
    }
    m.leave(fp);
}

fn area051_prog_2b63b0__water_se(m: &mut Mem<'_>, mut mode: u32) {
    m.w_f32(0x547220u32, Ps2F32::from_bits(0x466a6000) /* 15000.0 */);
    m.w_f32(0x547220u32.wrapping_add(4), Ps2F32::from_bits(0x453b8000) /* 3000.0 */);
    m.w_f32(0x547220u32.wrapping_add(8), Ps2F32::from_bits(0x45e10000) /* 7200.0 */);
    m.w_f32(0x547220u32.wrapping_add(0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
    {
        let __t1: u32 = 0x2050c00u32;
        let __t2: u32 = 0x515u32;
        let __t3: u32 = 0x547220u32;
        let __t4: u32 = mode;
        let __t5: i8 = 0i8;
        let __t6: u8 = 0u8;
        {
        let _ = m.call(0x22ba60, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), rt::sx(__t4), __t5 as i64 as u64, __t6 as u64], &[]);
    }
    };
}

fn area051_prog_2b63b0__route_set(m: &mut Mem<'_>, mut on: u8) {
    let mut pMap: u32 = 0u32;
    let mut pInfo: u32 = 0u32;
    let mut no: u32 = 0u32;
    pMap = {
        let __t1: u32 = 0x526f20u32;
        let __t2: i32 = (-1i32);
        (m.call(0x28a6c0, &[rt::sx(__t1), __t2 as i64 as u64], &[]).0 as u32)
    };
    if (pMap != 0) {
        no = 24u32;
        'l0: loop {
            m.step();
            if !(((no as i32) < 105i32)) {
                break;
            }
            pInfo = {
                let __t3: u32 = 0x526f20u32;
                let __t4: u32 = pMap;
                let __t5: u32 = no;
                (m.call(0x289c60, &[rt::sx(__t3), rt::sx(__t4), rt::sx(__t5)], &[]).0 as u32)
            };
            if (pInfo != 0) {
                m.w_u8(pInfo.wrapping_add(6 /* ROUTE_AREA_INFO::m6 */), on);
            }
            no = no.wrapping_add(1u32);
        }
    }
}

fn area051_prog_2b63b0__pl_item_lv(m: &mut Mem<'_>, mut p: u32) -> u8 {
    let mut lv: u8 = 0u8;
    if {
        let __t1: u32 = p;
        area051_prog_2b63b0__pl_kind_is_main(m, __t1)
    } {
        return 0u8;
    }
    if (((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
        lv = 1u8;
    } else {
        lv = 2u8;
    }
    return lv;
}

fn area051_prog_2b63b0__pl_kind_is_main(m: &mut Mem<'_>, mut p: u32) -> bool {
    return ((((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32) == 0i32) || (((m.r_u16(p.wrapping_add(off!(PL_CMN_DATA, id))) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

fn area051_prog_2b63b0__bgse(m: &mut Mem<'_>, mut rno: i32) {
    let fp = m.enter(0x10);
    if (m.r_i32(0x4b1d8cu32) == 0i32) {
        {
            let __t1: u32 = 0x40c00u32;
            let __t2: u32 = 0x511u32;
            let __t3: u32 = 0x0u32;
            let __t4: u32 = 0u32;
            let __t5: i8 = 0i8;
            let __t6: u8 = 0u8;
            {
            let _ = m.call(0x22ba60, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), rt::sx(__t4), __t5 as i64 as u64, __t6 as u64], &[]);
        }
        };
        m.w_i32(0x4b1d8cu32, 0x12ci32);
    }
    {
        let __a = 0x4b1d8cu32;
        let __v = (m.r_i32(0x4b1d8cu32)).wrapping_sub(1i32);
        m.w_i32(__a, __v);
    }
    if (m.r_i32(0x4b1d90u32) == 0i32) {
        {
            let __t7: u32 = 0x60c00u32;
            let __t8: u32 = 0x512u32;
            let __t9: u32 = 0x0u32;
            let __t10: u32 = 0u32;
            let __t11: i8 = 0i8;
            let __t12: u8 = 0u8;
            {
            let _ = m.call(0x22ba60, &[rt::sx(__t7), rt::sx(__t8), rt::sx(__t9), rt::sx(__t10), __t11 as i64 as u64, __t12 as u64], &[]);
        }
        };
        m.w_i32(0x4b1d90u32, 0x258i32);
    }
    {
        let __a = 0x4b1d90u32;
        let __v = (m.r_i32(0x4b1d90u32)).wrapping_sub(1i32);
        m.w_i32(__a, __v);
    }
    {
        for __i in 0..16u32 {
            m.w_u8((fp + 0) + __i, 0);
        }
        m.w_f32(((fp + 0) + 0), Ps2F32::from_bits(0x46584000) /* 13840.0 */);
        m.w_f32(((fp + 0) + 4), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        m.w_f32(((fp + 0) + 8), Ps2F32::from_bits(0x46960000) /* 19200.0 */);
        m.w_f32(((fp + 0) + 0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
        's0: {
            match rno {
                0i32 => {
                    {
                        let __t13: u32 = 0x100c00u32;
                        let __t14: u32 = 0x510u32;
                        let __t15: u32 = (fp + 0);
                        let __t16: u32 = 0u32;
                        let __t17: i8 = 0i8;
                        let __t18: u8 = 0u8;
                        {
                        let _ = m.call(0x22ba60, &[rt::sx(__t13), rt::sx(__t14), rt::sx(__t15), rt::sx(__t16), __t17 as i64 as u64, __t18 as u64], &[]);
                    }
                    };
                }
                1i32 => {
                    {
                        let __t19: u32 = 0x100c00u32;
                        let __t20: u32 = 0x510u32;
                        let __t21: u32 = (fp + 0);
                        let __t22: u32 = 4u32;
                        let __t23: i8 = 0i8;
                        let __t24: u8 = 0u8;
                        {
                        let _ = m.call(0x22ba60, &[rt::sx(__t19), rt::sx(__t20), rt::sx(__t21), rt::sx(__t22), __t23 as i64 as u64, __t24 as u64], &[]);
                    }
                    };
                }
                _ => {}
            }
        }
    }
    m.leave(fp);
}

fn run_2b63b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area051_prog_2b63b0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i32);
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

