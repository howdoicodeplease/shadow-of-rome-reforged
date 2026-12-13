//! Draft translations of `c_cockpit` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classCOCKPIT::entry_new_salvo_name` at `0x2064f0` (4000 bytes), from `c_cockpit/2064f0_entry_new_salvo_name.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - float to unsigned int conversion (sequence unverified)
pub fn entry_new_salvo_name_2064f0(
    g: &mut dyn Guest,
    this: u32,
    salvo_id: u8,
    disp_mode: u8,
) -> u8 {
    let mut m = Mem::new(g);
    entry_new_salvo_name_2064f0_body(&mut m, this, salvo_id, disp_mode)
}

fn entry_new_salvo_name_2064f0_body(
    m: &mut Mem<'_>,
    this: u32,
    mut salvo_id: u8,
    mut disp_mode: u8,
) -> u8 {
    let fp = m.enter(0x10);
    let mut wait_disp_timer: u8 = 0u8;
    let mut rgb: u32 = 0u32;
    let mut palpha: u32 = 0u32;
    let mut palpha_add: u32 = 0u32;
    let mut pdisp_timer: u32 = 0u32;
    let mut phosei_x: u32 = 0u32;
    let mut phosei_y: u32 = 0u32;
    let mut phosei_mag: u32 = 0u32;
    let mut psalvo_disp_timer: u32 = 0u32;
    let mut pmag_add: u32 = 0u32;
    let mut salvo_name_disp_timer: u32 = 0u32;
    let mut rno: u32 = 0u32;
    let mut pos_y0: u8 = 0u8;
    let mut pos_y1: u8 = 0u8;
    let mut def_mag: u32 = 0u32;
    's0: {
        match (disp_mode as i32) {
            0i32 => {
                rno = 0x503a80u32;
                palpha = 0x4b1c4cu32;
                palpha_add = 0x4b1c50u32;
                pmag_add = 0x4b1c68u32;
                pdisp_timer = 0x4b1c54u32;
                pos_y0 = 112u8;
                psalvo_disp_timer = 0x4b1c64u32;
                pos_y1 = 224u8;
                def_mag = 224u32;
                phosei_x = 0x4b1c58u32;
                phosei_y = 0x4b1c5cu32;
                phosei_mag = 0x4b1c60u32;
                salvo_name_disp_timer =
                    this.wrapping_add(0x4438 /* classCOCKPIT::mSalvo_name_disp_timer */);
                wait_disp_timer = 100u8;
                if ((((m.r_u16(this.wrapping_add(0x4436 /* classCOCKPIT::mSalvo_no */)) as i32)
                    .wrapping_sub(81i32) as u32)
                    <= 1u32)
                    || ((m.r_u16(this.wrapping_add(0x4436 /* classCOCKPIT::mSalvo_no */)) as i32)
                        == 153i32))
                {
                    rgb = 0x4040c0u32;
                } else {
                    rgb = 0x2050e0u32;
                }
            }
            1i32 => {
                rno = 0x503a80u32.wrapping_add(1);
                palpha = 0x4b1c6cu32;
                palpha_add = 0x4b1c70u32;
                pmag_add = 0x4b1c88u32;
                pdisp_timer = 0x4b1c74u32;
                rgb = 0x20e0e0u32;
                psalvo_disp_timer = 0x4b1c84u32;
                pos_y1 = 224u8;
                pos_y0 = 0u8;
                phosei_x = 0x4b1c78u32;
                phosei_y = 0x4b1c7cu32;
                salvo_name_disp_timer =
                    this.wrapping_add(0x4440 /* classCOCKPIT::mA_salvo_name_disp_timer */);
                def_mag = ((rt::div_s32(
                    m.r_i32(this.wrapping_add(0x444c /* classCOCKPIT::mA_count */)),
                    12i32,
                ))
                .wrapping_add(128i32) as u32);
                phosei_mag = 0x4b1c80u32;
                if (def_mag > 0x1c0u32) {
                    def_mag = 0x1c0u32;
                }
                wait_disp_timer = ((rt::div_s32(
                    m.r_i32(this.wrapping_add(0x444c /* classCOCKPIT::mA_count */)),
                    25i32,
                ))
                .wrapping_add(10i32) as u8);
                if ((wait_disp_timer as i32) > 100i32) {
                    wait_disp_timer = 100u8;
                }
            }
            _ => {
                let __r = 0u8;
                m.leave(fp);
                return __r;
            }
        }
    }
    's0: {
        let __entry: usize = match (m.r_u8(rno) as i32) {
            0i32 => 0,
            1i32 => 1,
            10i32 => 2,
            11i32 => 3,
            20i32 => 4,
            21i32 => 5,
            22i32 => 6,
            23i32 => 7,
            _ => 8,
        };
        if __entry <= 0 {
            m.w_u8(palpha, 64u8);
            m.w_u16(phosei_x, 0u16);
            m.w_u16(phosei_y, 0u16);
            let _ = {
                let __t1: u32 = 0x502a04u32;
                let __t2: u32 = (fp + 0);
                let __t3: u32 = (salvo_id as u32);
                let __t4: u32 = 0u32;
                let __t5: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t1),
                        rt::sx(__t2),
                        rt::sx(__t3),
                        rt::sx(__t4),
                        __t5 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = (fp + 0).wrapping_add(8);
                let __v = (((m.r_i32((fp + 0).wrapping_add(8)) as u32).wrapping_mul(def_mag))
                    .wrapping_shr(8u32) as i32);
                m.w_i32(__a, __v);
            }
            let _ = {
                let __t6: u32 = 0x502a04u32;
                let __t7: u32 = (salvo_id as u32);
                let __t8: u32 = 20u32;
                let __t9: i32 = ((m.r_u16(phosei_x) as i32)
                    .wrapping_sub(m.r_i32((fp + 0).wrapping_add(8))))
                .wrapping_shl(4u32);
                let __t10: i32 =
                    ((pos_y0 as i32).wrapping_add((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t11: i32 = 0xfffff9i32;
                let __t12: i32 = 2i32;
                let __t13: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t14: i32 = (def_mag as i32);
                let __t15: i32 = (def_mag as i32);
                let __t16: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t6),
                        rt::sx(__t7),
                        rt::sx(__t8),
                        __t9 as i64 as u64,
                        __t10 as i64 as u64,
                        __t11 as i64 as u64,
                        __t12 as i64 as u64,
                        rt::sx(__t13),
                        __t14 as i64 as u64,
                        __t15 as i64 as u64,
                        __t16 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t17: u32 = 0x502a04u32;
                let __t18: u32 = (salvo_id as u32);
                let __t19: u32 = 20u32;
                let __t20: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t21: i32 =
                    ((pos_y0 as i32).wrapping_add((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t22: i32 = 0xfffff9i32;
                let __t23: i32 = 2i32;
                let __t24: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t25: i32 = (def_mag as i32);
                let __t26: i32 = (def_mag as i32);
                let __t27: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t17),
                        rt::sx(__t18),
                        rt::sx(__t19),
                        __t20 as i64 as u64,
                        __t21 as i64 as u64,
                        __t22 as i64 as u64,
                        __t23 as i64 as u64,
                        rt::sx(__t24),
                        __t25 as i64 as u64,
                        __t26 as i64 as u64,
                        __t27 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t28: u32 = 0x502a04u32;
                let __t29: u32 = (salvo_id as u32);
                let __t30: u32 = 20u32;
                let __t31: i32 = ((m.r_u16(phosei_x) as i32)
                    .wrapping_sub(m.r_i32((fp + 0).wrapping_add(8))))
                .wrapping_shl(4u32);
                let __t32: i32 =
                    ((pos_y1 as i32).wrapping_sub((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t33: i32 = 0xfffff9i32;
                let __t34: i32 = 2i32;
                let __t35: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t36: i32 = (def_mag as i32);
                let __t37: i32 = (def_mag as i32);
                let __t38: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t28),
                        rt::sx(__t29),
                        rt::sx(__t30),
                        __t31 as i64 as u64,
                        __t32 as i64 as u64,
                        __t33 as i64 as u64,
                        __t34 as i64 as u64,
                        rt::sx(__t35),
                        __t36 as i64 as u64,
                        __t37 as i64 as u64,
                        __t38 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t39: u32 = 0x502a04u32;
                let __t40: u32 = (salvo_id as u32);
                let __t41: u32 = 20u32;
                let __t42: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t43: i32 =
                    ((pos_y1 as i32).wrapping_sub((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t44: i32 = 0xfffff9i32;
                let __t45: i32 = 2i32;
                let __t46: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t47: i32 = (def_mag as i32);
                let __t48: i32 = (def_mag as i32);
                let __t49: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t39),
                        rt::sx(__t40),
                        rt::sx(__t41),
                        __t42 as i64 as u64,
                        __t43 as i64 as u64,
                        __t44 as i64 as u64,
                        __t45 as i64 as u64,
                        rt::sx(__t46),
                        __t47 as i64 as u64,
                        __t48 as i64 as u64,
                        __t49 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = rno;
                    let __v = ((m.r_u8(rno) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            break 's0;
        }
        if __entry <= 1 {
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = phosei_x;
                    let __v = ((m.r_u16(phosei_x) as i32).wrapping_add(18i32) as u16);
                    m.w_u16(__a, __v);
                }
                {
                    let __a = phosei_y;
                    let __v = ((m.r_u16(phosei_y) as i32).wrapping_add(4i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            let _ = {
                let __t50: u32 = 0x502a04u32;
                let __t51: u32 = (fp + 0);
                let __t52: u32 = (salvo_id as u32);
                let __t53: u32 = 0u32;
                let __t54: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t50),
                        rt::sx(__t51),
                        rt::sx(__t52),
                        rt::sx(__t53),
                        __t54 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = (fp + 0).wrapping_add(8);
                let __v = (((m.r_i32((fp + 0).wrapping_add(8)) as u32).wrapping_mul(def_mag))
                    .wrapping_shr(8u32) as i32);
                m.w_i32(__a, __v);
            }
            if ((m.r_u16(phosei_x) as i32).wrapping_sub(m.r_i32((fp + 0).wrapping_add(8)))
                >= 0x100i32.wrapping_sub(rt::div_s32(m.r_i32((fp + 0).wrapping_add(8)), 2i32)))
            {
                {
                    let __a = phosei_x;
                    let __v = ((rt::div_s32(m.r_i32((fp + 0).wrapping_add(8)), 2i32))
                        .wrapping_add(0x100i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            if ((m.r_u16(phosei_y) as i32)
                >= (rt::div_s32(m.r_i32((fp + 0).wrapping_add(0xc)), 2i32)).wrapping_add(56i32))
            {
                {
                    let __a = phosei_y;
                    let __v = ((rt::div_s32(m.r_i32((fp + 0).wrapping_add(0xc)), 2i32))
                        .wrapping_add(56i32) as u16);
                    m.w_u16(__a, __v);
                }
                if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                    m.w_u8(rno, 20u8);
                }
            }
            let _ = {
                let __t55: u32 = 0x502a04u32;
                let __t56: u32 = (salvo_id as u32);
                let __t57: u32 = 20u32;
                let __t58: i32 = ((m.r_u16(phosei_x) as i32)
                    .wrapping_sub(m.r_i32((fp + 0).wrapping_add(8))))
                .wrapping_shl(4u32);
                let __t59: i32 =
                    ((pos_y0 as i32).wrapping_add((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t60: i32 = 0xfffff9i32;
                let __t61: i32 = 2i32;
                let __t62: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t63: i32 = (def_mag as i32);
                let __t64: i32 = (def_mag as i32);
                let __t65: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t55),
                        rt::sx(__t56),
                        rt::sx(__t57),
                        __t58 as i64 as u64,
                        __t59 as i64 as u64,
                        __t60 as i64 as u64,
                        __t61 as i64 as u64,
                        rt::sx(__t62),
                        __t63 as i64 as u64,
                        __t64 as i64 as u64,
                        __t65 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t66: u32 = 0x502a04u32;
                let __t67: u32 = (salvo_id as u32);
                let __t68: u32 = 20u32;
                let __t69: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t70: i32 =
                    ((pos_y0 as i32).wrapping_add((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t71: i32 = 0xfffff9i32;
                let __t72: i32 = 2i32;
                let __t73: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t74: i32 = (def_mag as i32);
                let __t75: i32 = (def_mag as i32);
                let __t76: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t66),
                        rt::sx(__t67),
                        rt::sx(__t68),
                        __t69 as i64 as u64,
                        __t70 as i64 as u64,
                        __t71 as i64 as u64,
                        __t72 as i64 as u64,
                        rt::sx(__t73),
                        __t74 as i64 as u64,
                        __t75 as i64 as u64,
                        __t76 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t77: u32 = 0x502a04u32;
                let __t78: u32 = (salvo_id as u32);
                let __t79: u32 = 20u32;
                let __t80: i32 = ((m.r_u16(phosei_x) as i32)
                    .wrapping_sub(m.r_i32((fp + 0).wrapping_add(8))))
                .wrapping_shl(4u32);
                let __t81: i32 =
                    ((pos_y1 as i32).wrapping_sub((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t82: i32 = 0xfffff9i32;
                let __t83: i32 = 2i32;
                let __t84: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t85: i32 = (def_mag as i32);
                let __t86: i32 = (def_mag as i32);
                let __t87: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t77),
                        rt::sx(__t78),
                        rt::sx(__t79),
                        __t80 as i64 as u64,
                        __t81 as i64 as u64,
                        __t82 as i64 as u64,
                        __t83 as i64 as u64,
                        rt::sx(__t84),
                        __t85 as i64 as u64,
                        __t86 as i64 as u64,
                        __t87 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t88: u32 = 0x502a04u32;
                let __t89: u32 = (salvo_id as u32);
                let __t90: u32 = 20u32;
                let __t91: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t92: i32 =
                    ((pos_y1 as i32).wrapping_sub((m.r_u16(phosei_y) as i32))).wrapping_shl(5u32);
                let __t93: i32 = 0xfffff9i32;
                let __t94: i32 = 2i32;
                let __t95: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t96: i32 = (def_mag as i32);
                let __t97: i32 = (def_mag as i32);
                let __t98: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t88),
                        rt::sx(__t89),
                        rt::sx(__t90),
                        __t91 as i64 as u64,
                        __t92 as i64 as u64,
                        __t93 as i64 as u64,
                        __t94 as i64 as u64,
                        rt::sx(__t95),
                        __t96 as i64 as u64,
                        __t97 as i64 as u64,
                        __t98 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            break 's0;
        }
        if __entry <= 2 {
            m.w_u8(palpha, 64u8);
            m.w_u16(phosei_x, 0u16);
            let _ = {
                let __t99: u32 = 0x502a04u32;
                let __t100: u32 = (fp + 0);
                let __t101: u32 = (salvo_id as u32);
                let __t102: u32 = 0u32;
                let __t103: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t99),
                        rt::sx(__t100),
                        rt::sx(__t101),
                        rt::sx(__t102),
                        __t103 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = (fp + 0).wrapping_add(8);
                let __v = (((m.r_i32((fp + 0).wrapping_add(8)) as u32).wrapping_mul(def_mag))
                    .wrapping_shr(8u32) as i32);
                m.w_i32(__a, __v);
            }
            let _ = {
                let __t104: u32 = 0x502a04u32;
                let __t105: u32 = (salvo_id as u32);
                let __t106: u32 = 20u32;
                let __t107: i32 = ((m.r_u16(phosei_x) as i32)
                    .wrapping_sub(m.r_i32((fp + 0).wrapping_add(8))))
                .wrapping_shl(4u32);
                let __t108: i32 = ((pos_y0 as i32).wrapping_add(rt::div_s32(
                    (pos_y1 as i32).wrapping_sub((pos_y0 as i32)),
                    2i32,
                )))
                .wrapping_shl(5u32);
                let __t109: i32 = 0xfffff9i32;
                let __t110: i32 = 2i32;
                let __t111: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t112: i32 = (def_mag as i32);
                let __t113: i32 = (def_mag as i32);
                let __t114: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t104),
                        rt::sx(__t105),
                        rt::sx(__t106),
                        __t107 as i64 as u64,
                        __t108 as i64 as u64,
                        __t109 as i64 as u64,
                        __t110 as i64 as u64,
                        rt::sx(__t111),
                        __t112 as i64 as u64,
                        __t113 as i64 as u64,
                        __t114 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t115: u32 = 0x502a04u32;
                let __t116: u32 = (salvo_id as u32);
                let __t117: u32 = 20u32;
                let __t118: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t119: i32 = ((pos_y0 as i32).wrapping_add(rt::div_s32(
                    (pos_y1 as i32).wrapping_sub((pos_y0 as i32)),
                    2i32,
                )))
                .wrapping_shl(5u32);
                let __t120: i32 = 0xfffff9i32;
                let __t121: i32 = 2i32;
                let __t122: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t123: i32 = (def_mag as i32);
                let __t124: i32 = (def_mag as i32);
                let __t125: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t115),
                        rt::sx(__t116),
                        rt::sx(__t117),
                        __t118 as i64 as u64,
                        __t119 as i64 as u64,
                        __t120 as i64 as u64,
                        __t121 as i64 as u64,
                        rt::sx(__t122),
                        __t123 as i64 as u64,
                        __t124 as i64 as u64,
                        __t125 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = rno;
                    let __v = ((m.r_u8(rno) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            break 's0;
        }
        if __entry <= 3 {
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = phosei_x;
                    let __v = ((m.r_u16(phosei_x) as i32).wrapping_add(16i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            let _ = {
                let __t126: u32 = 0x502a04u32;
                let __t127: u32 = (fp + 0);
                let __t128: u32 = (salvo_id as u32);
                let __t129: u32 = 0u32;
                let __t130: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t126),
                        rt::sx(__t127),
                        rt::sx(__t128),
                        rt::sx(__t129),
                        __t130 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = (fp + 0).wrapping_add(8);
                let __v = (((m.r_i32((fp + 0).wrapping_add(8)) as u32).wrapping_mul(def_mag))
                    .wrapping_shr(8u32) as i32);
                m.w_i32(__a, __v);
            }
            if ((m.r_u16(phosei_x) as i32).wrapping_sub(m.r_i32((fp + 0).wrapping_add(8)))
                >= 0x100i32.wrapping_sub(rt::div_s32(m.r_i32((fp + 0).wrapping_add(8)), 2i32)))
            {
                {
                    let __a = phosei_x;
                    let __v = ((rt::div_s32(m.r_i32((fp + 0).wrapping_add(8)), 2i32))
                        .wrapping_add(0x100i32) as u16);
                    m.w_u16(__a, __v);
                }
                if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                    m.w_u8(rno, 20u8);
                }
            }
            let _ = {
                let __t131: u32 = 0x502a04u32;
                let __t132: u32 = (salvo_id as u32);
                let __t133: u32 = 20u32;
                let __t134: i32 = ((m.r_u16(phosei_x) as i32)
                    .wrapping_sub(m.r_i32((fp + 0).wrapping_add(8))))
                .wrapping_shl(4u32);
                let __t135: i32 = ((pos_y0 as i32).wrapping_add(rt::div_s32(
                    (pos_y1 as i32).wrapping_sub((pos_y0 as i32)),
                    2i32,
                )))
                .wrapping_shl(5u32);
                let __t136: i32 = 0xfffff9i32;
                let __t137: i32 = 2i32;
                let __t138: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t139: i32 = (def_mag as i32);
                let __t140: i32 = (def_mag as i32);
                let __t141: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t131),
                        rt::sx(__t132),
                        rt::sx(__t133),
                        __t134 as i64 as u64,
                        __t135 as i64 as u64,
                        __t136 as i64 as u64,
                        __t137 as i64 as u64,
                        rt::sx(__t138),
                        __t139 as i64 as u64,
                        __t140 as i64 as u64,
                        __t141 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t142: u32 = 0x502a04u32;
                let __t143: u32 = (salvo_id as u32);
                let __t144: u32 = 20u32;
                let __t145: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t146: i32 = ((pos_y0 as i32).wrapping_add(rt::div_s32(
                    (pos_y1 as i32).wrapping_sub((pos_y0 as i32)),
                    2i32,
                )))
                .wrapping_shl(5u32);
                let __t147: i32 = 0xfffff9i32;
                let __t148: i32 = 2i32;
                let __t149: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t150: i32 = (def_mag as i32);
                let __t151: i32 = (def_mag as i32);
                let __t152: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t142),
                        rt::sx(__t143),
                        rt::sx(__t144),
                        __t145 as i64 as u64,
                        __t146 as i64 as u64,
                        __t147 as i64 as u64,
                        __t148 as i64 as u64,
                        rt::sx(__t149),
                        __t150 as i64 as u64,
                        __t151 as i64 as u64,
                        __t152 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            break 's0;
        }
        if __entry <= 4 {
            m.w_u8(palpha, 64u8);
            m.w_u8(palpha_add, 0u8);
            m.w_u16(phosei_mag, (def_mag as u16));
            m.w_u16(pmag_add, 0u16);
            m.w_u8(pdisp_timer, 0u8);
            m.w_u8(rno, 21u8);
        }
        if __entry <= 5 {
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = phosei_mag;
                    let __v = ((m.r_u16(phosei_mag) as i32).wrapping_add((m.r_u16(pmag_add) as i32))
                        as u16);
                    m.w_u16(__a, __v);
                }
                if ((m.r_u16(phosei_mag) as i32) >= 0x140i32) {
                    m.w_u16(phosei_mag, 0x140u16);
                }
                {
                    let __a = pdisp_timer;
                    let __v = ((m.r_u8(pdisp_timer) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
                if ((m.r_u8(pdisp_timer) as i32) > 15i32) {
                    m.w_u8(pdisp_timer, 0u8);
                    m.w_u8(palpha_add, 0u8);
                    m.w_u8(rno, 22u8);
                    if ((disp_mode as i32) == 0i32) {
                        {
                            let __t153: u32 = 0x10000400u32;
                            let __t154: u32 = 0x8888u32;
                            let __t155: u32 = 0x0u32;
                            let __t156: u32 = 0u32;
                            let __t157: i8 = 0i8;
                            let __t158: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t153),
                                        rt::sx(__t154),
                                        rt::sx(__t155),
                                        rt::sx(__t156),
                                        __t157 as i64 as u64,
                                        __t158 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                } else {
                    if ((m.r_u16(pmag_add) as i32) <= 23i32) {
                        {
                            let __a = pmag_add;
                            let __v = ((m.r_u16(pmag_add) as i32).wrapping_add(1i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    } else {
                        if ((m.r_u16(pmag_add) as i32) <= 39i32) {
                            {
                                let __a = pmag_add;
                                let __v = ((m.r_u16(pmag_add) as i32).wrapping_add(2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        } else {
                            {
                                let __a = pmag_add;
                                let __v = ((m.r_u16(pmag_add) as i32).wrapping_add(3i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                }
                {
                    let __a = palpha;
                    let __v =
                        ((m.r_u8(palpha) as i32).wrapping_add((m.r_u8(palpha_add) as i32)) as u8);
                    m.w_u8(__a, __v);
                }
                if ((m.r_u8(palpha) as i32) > 128i32) {
                    m.w_u8(palpha, 128u8);
                }
                if ((m.r_u8(palpha_add) as i32) <= 23i32) {
                    {
                        let __a = palpha_add;
                        let __v = ((m.r_u8(palpha_add) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                } else {
                    if ((m.r_u8(palpha_add) as i32) <= 39i32) {
                        {
                            let __a = palpha_add;
                            let __v = ((m.r_u8(palpha_add) as i32).wrapping_add(2i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    } else {
                        {
                            let __a = palpha_add;
                            let __v = ((m.r_u8(palpha_add) as i32).wrapping_add(3i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            let _ = {
                let __t159: u32 = 0x502a04u32;
                let __t160: u32 = (fp + 0);
                let __t161: u32 = (salvo_id as u32);
                let __t162: u32 = 0u32;
                let __t163: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t159),
                        rt::sx(__t160),
                        rt::sx(__t161),
                        rt::sx(__t162),
                        __t163 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = phosei_x;
                let __v = (((((Ps2F32::from_i32(m.r_i32((fp + 0).wrapping_add(8)) as i32)
                    * (Ps2F32::from_i32(m.r_u16(phosei_mag) as i32)
                        / Ps2F32::from_bits(0x43800000)/* 256.0 */))
                    / Ps2F32::from_bits(0x40000000)/* 2.0 */)
                    + Ps2F32::from_bits(0x43800000)/* 256.0 */)
                .to_i32() as u32) as u16);
                m.w_u16(__a, __v);
            }
            let _ = {
                let __t164: u32 = 0x502a04u32;
                let __t165: u32 = (salvo_id as u32);
                let __t166: u32 = 20u32;
                let __t167: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t168: i32 = ((pos_y0 as i32).wrapping_add(rt::div_s32(
                    (pos_y1 as i32).wrapping_sub((pos_y0 as i32)),
                    2i32,
                )))
                .wrapping_shl(5u32);
                let __t169: i32 = 0xfffff9i32;
                let __t170: i32 = 2i32;
                let __t171: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t172: i32 = (m.r_u16(phosei_mag) as i32);
                let __t173: i32 = (m.r_u16(phosei_mag) as i32);
                let __t174: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t164),
                        rt::sx(__t165),
                        rt::sx(__t166),
                        __t167 as i64 as u64,
                        __t168 as i64 as u64,
                        __t169 as i64 as u64,
                        __t170 as i64 as u64,
                        rt::sx(__t171),
                        __t172 as i64 as u64,
                        __t173 as i64 as u64,
                        __t174 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            break 's0;
        }
        if __entry <= 6 {
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = pdisp_timer;
                    let __v = ((m.r_u8(pdisp_timer) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
                if ((m.r_u8(pdisp_timer) as i32) > (wait_disp_timer as i32)) {
                    m.w_u8(rno, 23u8);
                    m.w_u8(palpha, 128u8);
                    m.w_u8(palpha_add, 0u8);
                    m.w_u16(psalvo_disp_timer, 0u16);
                }
            }
            let _ = {
                let __t175: u32 = 0x502a04u32;
                let __t176: u32 = (fp + 0);
                let __t177: u32 = (salvo_id as u32);
                let __t178: u32 = 0u32;
                let __t179: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t175),
                        rt::sx(__t176),
                        rt::sx(__t177),
                        rt::sx(__t178),
                        __t179 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = phosei_x;
                let __v = (((((Ps2F32::from_i32(m.r_i32((fp + 0).wrapping_add(8)) as i32)
                    * (Ps2F32::from_i32(m.r_u16(phosei_mag) as i32)
                        / Ps2F32::from_bits(0x43800000)/* 256.0 */))
                    / Ps2F32::from_bits(0x40000000)/* 2.0 */)
                    + Ps2F32::from_bits(0x43800000)/* 256.0 */)
                .to_i32() as u32) as u16);
                m.w_u16(__a, __v);
            }
            let _ = {
                let __t180: u32 = 0x502a04u32;
                let __t181: u32 = (salvo_id as u32);
                let __t182: u32 = 20u32;
                let __t183: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t184: i32 = ((pos_y0 as i32).wrapping_add(rt::div_s32(
                    (pos_y1 as i32).wrapping_sub((pos_y0 as i32)),
                    2i32,
                )))
                .wrapping_shl(5u32);
                let __t185: i32 = 0xfffff9i32;
                let __t186: i32 = 2i32;
                let __t187: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t188: i32 = (m.r_u16(phosei_mag) as i32);
                let __t189: i32 = (m.r_u16(phosei_mag) as i32);
                let __t190: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t180),
                        rt::sx(__t181),
                        rt::sx(__t182),
                        __t183 as i64 as u64,
                        __t184 as i64 as u64,
                        __t185 as i64 as u64,
                        __t186 as i64 as u64,
                        rt::sx(__t187),
                        __t188 as i64 as u64,
                        __t189 as i64 as u64,
                        __t190 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            break 's0;
        }
        if __entry <= 7 {
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = phosei_mag;
                    let __v = ((m.r_u16(phosei_mag) as i32).wrapping_add((m.r_u16(pmag_add) as i32))
                        as u16);
                    m.w_u16(__a, __v);
                }
                if ((m.r_u16(pmag_add) as i32) <= 7i32) {
                    {
                        let __a = pmag_add;
                        let __v = ((m.r_u16(pmag_add) as i32).wrapping_add(1i32) as u16);
                        m.w_u16(__a, __v);
                    }
                } else {
                    if ((m.r_u16(pmag_add) as i32) <= 23i32) {
                        {
                            let __a = pmag_add;
                            let __v = ((m.r_u16(pmag_add) as i32).wrapping_add(3i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    } else {
                        {
                            let __a = pmag_add;
                            let __v = ((m.r_u16(pmag_add) as i32).wrapping_add(5i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                }
                if ((m.r_u8(palpha_add) as i32) < (m.r_u8(palpha) as i32)) {
                    {
                        let __a = palpha;
                        let __v = ((m.r_u8(palpha) as i32).wrapping_sub((m.r_u8(palpha_add) as i32))
                            as u8);
                        m.w_u8(__a, __v);
                    }
                    if ((m.r_u8(palpha_add) as i32) <= 63i32) {
                        {
                            let __a = palpha_add;
                            let __v = ((m.r_u8(palpha_add) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    } else {
                        if ((m.r_u8(palpha_add) as i32) <= 95i32) {
                            {
                                let __a = palpha_add;
                                let __v = ((m.r_u8(palpha_add) as i32).wrapping_add(2i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        } else {
                            {
                                let __a = palpha_add;
                                let __v = ((m.r_u8(palpha_add) as i32).wrapping_add(3i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                } else {
                    m.w_u8(palpha, 0u8);
                }
            }
            let _ = {
                let __t191: u32 = 0x502a04u32;
                let __t192: u32 = (fp + 0);
                let __t193: u32 = (salvo_id as u32);
                let __t194: u32 = 0u32;
                let __t195: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t191),
                        rt::sx(__t192),
                        rt::sx(__t193),
                        rt::sx(__t194),
                        __t195 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = phosei_x;
                let __v = (((((Ps2F32::from_i32(m.r_i32((fp + 0).wrapping_add(8)) as i32)
                    * (Ps2F32::from_i32(m.r_u16(phosei_mag) as i32)
                        / Ps2F32::from_bits(0x43800000)/* 256.0 */))
                    / Ps2F32::from_bits(0x40000000)/* 2.0 */)
                    + Ps2F32::from_bits(0x43800000)/* 256.0 */)
                .to_i32() as u32) as u16);
                m.w_u16(__a, __v);
            }
            let _ = {
                let __t196: u32 = 0x502a04u32;
                let __t197: u32 = (salvo_id as u32);
                let __t198: u32 = 20u32;
                let __t199: i32 =
                    (0x200i32.wrapping_sub((m.r_u16(phosei_x) as i32))).wrapping_shl(4u32);
                let __t200: i32 = ((pos_y0 as i32).wrapping_add(rt::div_s32(
                    (pos_y1 as i32).wrapping_sub((pos_y0 as i32)),
                    2i32,
                )))
                .wrapping_shl(5u32);
                let __t201: i32 = 0xfffff9i32;
                let __t202: i32 = 2i32;
                let __t203: u32 = (((m.r_u8(palpha) as i32).wrapping_shl(24u32) as u32) | rgb);
                let __t204: i32 = (m.r_u16(phosei_mag) as i32);
                let __t205: i32 = (m.r_u16(phosei_mag) as i32);
                let __t206: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t196),
                        rt::sx(__t197),
                        rt::sx(__t198),
                        __t199 as i64 as u64,
                        __t200 as i64 as u64,
                        __t201 as i64 as u64,
                        __t202 as i64 as u64,
                        rt::sx(__t203),
                        __t204 as i64 as u64,
                        __t205 as i64 as u64,
                        __t206 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            if !((m.r_u32(0x4ea170u32) & 0x8000u32) != 0) {
                {
                    let __a = psalvo_disp_timer;
                    let __v = ((m.r_u16(psalvo_disp_timer) as i32).wrapping_add(1i32) as u16);
                    m.w_u16(__a, __v);
                }
                if ((m.r_u16(psalvo_disp_timer) as i32) >= 120i32) {
                    m.w_i32(salvo_name_disp_timer, 0i32);
                    if ((disp_mode as i32) == 0i32) {
                        m.w_u16(
                            this.wrapping_add(0x4436 /* classCOCKPIT::mSalvo_no */),
                            0xffffu16,
                        );
                    }
                    {
                        let __r = 0u8;
                        m.leave(fp);
                        return __r;
                    }
                }
            }
            break 's0;
        }
    }
    {
        let __r = 1u8;
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_2064f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        entry_new_salvo_name_2064f0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
            rt_arg(int, 2) as u8,
        ) as u64,
        Ps2F32::ZERO,
    )
}

/// `classCOCKPIT::level_disp_trans` at `0x207490` (5680 bytes), from `c_cockpit/207490_level_disp_trans.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn level_disp_trans_207490(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    level_disp_trans_207490_body(&mut m, this)
}

fn level_disp_trans_207490_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let fp = m.enter(0x32);
    let mut str_pos_x: i32 = 0i32;
    let mut total_size: u8 = 0u8;
    let mut disp_number: u8 = 0u8;
    let mut disp_id: u8 = 0u8;
    let mut i: u8 = 0u8;
    let mut number: u32 = 0u32;
    let mut rgb: u32 = 0u32;
    let mut test_y_hosei: i32 = 0i32;
    let mut keep_total_size: i32 = 0i32;
    let mut skip_flag: u8 = 0u8;
    let mut pSprt: u32 = 0u32;
    let mut pPl: u32 = 0u32;
    let mut x_hosei: u16 = 0u16;
    let mut pPg: u32 = 0u32;
    let mut w0: i16 = 0i16;
    let mut meter: i32 = 0i32;
    let mut pPg_2: u32 = 0u32;
    let mut x1: i16 = 0i16;
    let mut pReg: u32 = 0u32;
    str_pos_x = 0i32;
    total_size = 0u8;
    number = 0u32;
    for __i in 0..10u32 {
        m.w_u8((fp + 0x10) + __i, 0);
    }
    m.w_u8(((fp + 0x10) + 0), 16u8);
    m.w_u8(((fp + 0x10) + 1), 16u8);
    m.w_u8(((fp + 0x10) + 2), 16u8);
    m.w_u8(((fp + 0x10) + 3), 16u8);
    m.w_u8(((fp + 0x10) + 4), 16u8);
    m.w_u8(((fp + 0x10) + 5), 16u8);
    m.w_u8(((fp + 0x10) + 6), 16u8);
    m.w_u8(((fp + 0x10) + 7), 16u8);
    m.w_u8(((fp + 0x10) + 8), 16u8);
    m.w_u8(((fp + 0x10) + 9), 16u8);
    for __i in 0..10u32 {
        m.w_u8((fp + 0x1c) + __i, 0);
    }
    m.w_u8(((fp + 0x1c) + 0), 1u8);
    m.w_u8(((fp + 0x1c) + 1), 1u8);
    m.w_u8(((fp + 0x1c) + 2), 1u8);
    m.w_u8(((fp + 0x1c) + 3), 0u8);
    m.w_u8(((fp + 0x1c) + 4), 0u8);
    m.w_u8(((fp + 0x1c) + 5), 0u8);
    m.w_u8(((fp + 0x1c) + 6), 1u8);
    m.w_u8(((fp + 0x1c) + 7), 0u8);
    m.w_u8(((fp + 0x1c) + 8), 1u8);
    m.w_u8(((fp + 0x1c) + 9), 0u8);
    for __i in 0..10u32 {
        m.w_u8((fp + 0x28) + __i, 0);
    }
    m.w_i8(((fp + 0x28) + 0), 0i8);
    m.w_i8(((fp + 0x28) + 1), 0i8);
    m.w_i8(((fp + 0x28) + 2), 0i8);
    m.w_i8(((fp + 0x28) + 3), 1i8);
    m.w_i8(((fp + 0x28) + 4), 0i8);
    m.w_i8(((fp + 0x28) + 5), 0i8);
    m.w_i8(((fp + 0x28) + 6), 0i8);
    m.w_i8(((fp + 0x28) + 7), 0i8);
    m.w_i8(((fp + 0x28) + 8), 0i8);
    m.w_i8(((fp + 0x28) + 9), 0i8);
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
    if ((m.r_u32(0x4ea16cu32) & 0x4000u32) != 0) {
        {
            let __r = 0i32;
            m.leave(fp);
            return __r;
        }
    }
    if !((m.r_u32(0x552230u32) & 0x2000000u32) != 0) {
        {
            let __r = 0i32;
            m.leave(fp);
            return __r;
        }
    }
    if ((m.r_u32(0x4ea16cu32) & 0x40000000u32) != 0) {
        {
            let __r = 0i32;
            m.leave(fp);
            return __r;
        }
    }
    if (m.r_i16(0x4f5742u32) != 0) {
        {
            let __r = 0i32;
            m.leave(fp);
            return __r;
        }
    }
    's0: {
        match ({
            {
                let __a = 0x4b1c48u32;
                let __v = m.r_u8(0x4ff574u32);
                m.w_u8(__a, __v);
            }
            let __t4: u8 = m.r_u8(0x4b1c48u32);
            __t4
        } as i32)
        {
            4i32 => {
                {
                    let __t5 = this.wrapping_add(off!(classCOCKPIT, mMeter_brink_timer));
                    {
                        let __a = __t5;
                        let __v = (m.r_i32(__t5)).wrapping_add(8i32);
                        m.w_i32(__a, __v);
                    }
                }
                {
                    let __a = this.wrapping_add(off!(classCOCKPIT, mMeter_brink_timer));
                    let __v = ((m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_brink_timer)))
                        as u8) as i32);
                    m.w_i32(__a, __v);
                }
                rgb = (128i32.wrapping_sub(
                    m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_brink_timer))),
                ) as u32);
                m.w_i32(
                    this.wrapping_add(off!(classCOCKPIT, mMeter_rgba)),
                    ((if ((rgb as i32) < 0i32) {
                        rgb.wrapping_neg()
                    } else {
                        rgb
                    }) as i32)
                        .wrapping_add(64i32),
                );
                {
                    let __a = this.wrapping_add(off!(classCOCKPIT, mMeter_rgba));
                    let __v = (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_rgba)))
                        | ((m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_rgba))))
                            .wrapping_shl(23u32)
                            | ((m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_rgba))))
                                .wrapping_shl(8u32)
                                | (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_rgba))))
                                    .wrapping_shl(16u32))));
                    m.w_i32(__a, __v);
                }
            }
            3i32 | 2i32 | 1i32 | 0i32 => {
                m.w_i32(
                    this.wrapping_add(off!(classCOCKPIT, mMeter_rgba)),
                    (-2139062144i32),
                );
                m.w_i32(
                    this.wrapping_add(off!(classCOCKPIT, mMeter_brink_timer)),
                    0i32,
                );
            }
            _ => {}
        }
    }
    if (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mSalvo_disp_timer))) > 0i32) {
        if (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mSalvo_disp_timer))) == 0x12ci32) {
            {
                let __t6: u32 = 0x10000400u32;
                let __t7: u32 = 0x8888u32;
                let __t8: u32 = 0x0u32;
                let __t9: u32 = 0u32;
                let __t10: i8 = 0i8;
                let __t11: u8 = 0u8;
                {
                    let _ = m.call(
                        0x22ba60,
                        &[
                            rt::sx(__t6),
                            rt::sx(__t7),
                            rt::sx(__t8),
                            rt::sx(__t9),
                            __t10 as i64 as u64,
                            __t11 as u64,
                        ],
                        &[],
                    );
                }
            };
            {
                let __t12 = this.wrapping_add(off!(classCOCKPIT, mSalvo_disp_timer));
                {
                    let __a = __t12;
                    let __v = (m.r_i32(__t12)).wrapping_sub(1i32);
                    m.w_i32(__a, __v);
                }
            }
        }
        if (((m.r_u8(pPl.wrapping_add(2 /* classPLAYER::mId */)) as i32) == 3i32)
            || ((m.r_u8(pPl.wrapping_add(2 /* classPLAYER::mId */)) as i32) == 10i32))
        {
            test_y_hosei = (-100i32);
        } else {
            test_y_hosei = (-110i32);
        }
        if (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mDisp_combo))) > 10i32) {
            number = ((m.r_i32(this.wrapping_add(off!(classCOCKPIT, mDisp_combo))))
                .wrapping_sub(9i32) as u32);
            total_size = 0u8;
            's0: {
                match ((level_disp_trans_207490__get_lang(m) as u8) as i32) {
                    1i32 | 2i32 => {
                        x_hosei = 0u16;
                    }
                    4i32 => {
                        x_hosei = 0u16;
                    }
                    5i32 => {
                        x_hosei = 0u16;
                    }
                    6i32 => {
                        x_hosei = 7u16;
                    }
                    7i32 => {
                        x_hosei = 0u16;
                    }
                    8i32 => {
                        x_hosei = 0u16;
                    }
                    _ => {}
                }
            }
            i = 0u8;
            'l0: loop {
                m.step();
                if !((i as i32) < 5i32) {
                    break;
                }
                disp_number = (rt::rem_u32(number, 10u32) as u8);
                disp_id = ((if ((disp_number as i32) == 0i32) {
                    45i32
                } else {
                    (disp_number as i32).wrapping_add(35i32)
                }) as u8);
                total_size = ((total_size as i32).wrapping_add(
                    (((m.r_u8((fp + 0x10).wrapping_add((disp_number as u32))) as i32).wrapping_sub(
                        (m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32),
                    ) as u8) as i32),
                ) as u8);
                str_pos_x = ((total_size as i32).wrapping_add(0x200i32)).wrapping_sub(
                    (m.r_u16(this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei))) as i32),
                );
                if (str_pos_x < 0x1f2i32.wrapping_sub((total_size as i32).wrapping_add(64i32))) {
                    str_pos_x = 0x1f2i32.wrapping_sub((total_size as i32).wrapping_add(64i32));
                }
                let _ = {
                    let __t13: u32 = 0x4ffb00u32;
                    let __t14: u32 = (disp_id as u32);
                    let __t15: u32 = 20u32;
                    let __t16: i32 = (str_pos_x.wrapping_sub((x_hosei as i32))).wrapping_shl(4u32);
                    let __t17: i32 = (((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32)))
                        as i32)
                        .wrapping_add(160i32))
                    .wrapping_add(test_y_hosei))
                    .wrapping_shl(5u32);
                    let __t18: i32 = 0xfffff9i32;
                    let __t19: i32 = 2i32;
                    let __t20: u32 = 0x807f7f7fu32;
                    let __t21: i32 = 0x100i32;
                    let __t22: i32 = 0x100i32;
                    let __t23: u16 = 0u16;
                    (m.call(
                        0x334c00,
                        &[
                            rt::sx(__t13),
                            rt::sx(__t14),
                            rt::sx(__t15),
                            __t16 as i64 as u64,
                            __t17 as i64 as u64,
                            __t18 as i64 as u64,
                            __t19 as i64 as u64,
                            rt::sx(__t20),
                            __t21 as i64 as u64,
                            __t22 as i64 as u64,
                            __t23 as u64,
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                if !({
                    number = rt::div_u32(number, 10u32);
                    let __t24: u32 = number;
                    __t24
                } != 0)
                {
                    break 'l0;
                }
                i = ((i as i32).wrapping_add(1i32) as u8);
            }
            {
                pSprt = m.r_u32(0x4ecd3cu32);
                m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Tag)), 0x80000000u32);
                m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Attribute)), 0x20280356u32);
                m.w_u32(pSprt.wrapping_add(8 /* SPRT_UV::Rgba */), 0x404f4f4fu32);
                {
                    let __a = pSprt.wrapping_add(0x20 /* SPRT_UV::Xy0 */);
                    let __v = ((((str_pos_x.wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32)
                        | (((((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32))) as i32)
                            .wrapping_add(160i32))
                        .wrapping_add(test_y_hosei))
                        .wrapping_mul(2i32))
                        .wrapping_add(0xf25i32))
                        .wrapping_shl(19u32)) as u32);
                    m.w_u32(__a, __v);
                }
                m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Z0)), 0xfffff9u32);
                m.w_u32(
                    pSprt.wrapping_add(0x28 /* SPRT_UV::Wh */),
                    ((((total_size as i32).wrapping_add(64i32)).wrapping_shl(4u32) | 0x300000i32)
                        as u32),
                );
                m.w_u32(pSprt.wrapping_add(0x18 /* SPRT_UV::Uv0 */), 0x1e00030u32);
                m.w_u32(pSprt.wrapping_add(0x1c /* SPRT_UV::Uv1 */), 0x2300050u32);
                {
                    let __a = pSprt.wrapping_add(off!(SPRT_UV, pTex_handle));
                    let __v = m.r_u32(0x4ff8d0u32);
                    m.w_u32(__a, __v);
                }
                m.w_u16(pSprt.wrapping_add(off!(SPRT_UV, Pix_no)), 0u16);
                m.w_u16(pSprt.wrapping_add(off!(SPRT_UV, Clut_no)), 0u16);
                {
                    let __t25 = pSprt.wrapping_add(off!(SPRT_UV, Attribute));
                    {
                        let __a = __t25;
                        let __v = (m.r_u32(__t25) | 0x32000u32);
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u8(pSprt.wrapping_add(off!(SPRT_UV, Fix)), 64u8);
                {
                    let __t26: u32 = 0x4f0800u32;
                    let __t27: u32 = pSprt;
                    let __t28: u32 = 1u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t26), rt::sx(__t27), rt::sx(__t28)],
                            &[],
                        );
                    }
                };
                m.w_u32(0x4ecd3cu32, pSprt.wrapping_add(0x30));
            }
            str_pos_x = 0x233i32.wrapping_sub(
                (m.r_u16(this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei))) as i32),
            );
            if (str_pos_x < 0x1d3i32) {
                str_pos_x = 0x1d3i32;
            }
            let _ = {
                let __t29: u32 = 0x4ffb00u32;
                let __t30: u32 = (fp + 0);
                let __t31: u32 = 90u32;
                let __t32: u32 = 0u32;
                let __t33: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t29),
                        rt::sx(__t30),
                        rt::sx(__t31),
                        rt::sx(__t32),
                        __t33 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t34: u32 = 0x4ffb00u32;
                let __t35: u32 = 90u32;
                let __t36: u32 = 20u32;
                let __t37: i32 = str_pos_x.wrapping_shl(4u32);
                let __t38: i32 = (test_y_hosei.wrapping_add(160i32)).wrapping_shl(5u32);
                let __t39: i32 = 0xfffff9i32;
                let __t40: i32 = 2i32;
                let __t41: u32 = 0x807f7f7fu32;
                let __t42: i32 = 0x100i32;
                let __t43: i32 = 0x100i32;
                let __t44: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t34),
                        rt::sx(__t35),
                        rt::sx(__t36),
                        __t37 as i64 as u64,
                        __t38 as i64 as u64,
                        __t39 as i64 as u64,
                        __t40 as i64 as u64,
                        rt::sx(__t41),
                        __t42 as i64 as u64,
                        __t43 as i64 as u64,
                        __t44 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
        }
        let _ = {
            let __t45: u32 = 0x502a04u32;
            let __t46: u32 = (fp + 0);
            let __t47: u32 = (((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32)
                & 255i32) as u32);
            let __t48: u32 = 0u32;
            let __t49: i32 = (-1i32);
            (m.call(
                0x334a40,
                &[
                    rt::sx(__t45),
                    rt::sx(__t46),
                    rt::sx(__t47),
                    rt::sx(__t48),
                    __t49 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        str_pos_x = 0x200i32
            .wrapping_sub((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei))) as i32));
        if (str_pos_x
            < 0x1f6i32.wrapping_sub(rt::div_s32(
                (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(12i32),
                16i32,
            )))
        {
            str_pos_x = 0x1f6i32.wrapping_sub(rt::div_s32(
                (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(12i32),
                16i32,
            ));
        }
        's0: {
            match ((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32) & 255i32) {
                81i32 | 82i32 | 153i32 => {
                    rgb = 0x4040c0u32;
                }
                7i32 => {
                    rgb = 0x20e0e0u32;
                }
                _ => {
                    rgb = 0x7f7f7fu32;
                }
            }
        }
        let _ = {
            let __t50: u32 = 0x502a04u32;
            let __t51: u32 = (((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32)
                & 255i32) as u32);
            let __t52: u32 = 20u32;
            let __t53: i32 = str_pos_x.wrapping_shl(4u32);
            let __t54: i32 = (test_y_hosei.wrapping_add(172i32)).wrapping_shl(5u32);
            let __t55: i32 = 0xfffff9i32;
            let __t56: i32 = 2i32;
            let __t57: u32 = (rgb | 0x80000000u32);
            let __t58: i32 = 192i32;
            let __t59: i32 = 192i32;
            let __t60: u16 = 0u16;
            (m.call(
                0x334c00,
                &[
                    rt::sx(__t50),
                    rt::sx(__t51),
                    rt::sx(__t52),
                    __t53 as i64 as u64,
                    __t54 as i64 as u64,
                    __t55 as i64 as u64,
                    __t56 as i64 as u64,
                    rt::sx(__t57),
                    __t58 as i64 as u64,
                    __t59 as i64 as u64,
                    __t60 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        {
            pSprt = m.r_u32(0x4ecd3cu32);
            m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Tag)), 0x80000000u32);
            m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Attribute)), 0x20280356u32);
            m.w_u32(pSprt.wrapping_add(8 /* SPRT_UV::Rgba */), 0x404f4f4fu32);
            m.w_u32(
                pSprt.wrapping_add(0x20 /* SPRT_UV::Xy0 */),
                ((((str_pos_x.wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32)
                    | (((test_y_hosei.wrapping_add(172i32)).wrapping_mul(2i32))
                        .wrapping_add(0xf25i32))
                    .wrapping_shl(19u32)) as u32),
            );
            m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Z0)), 0xfffff9u32);
            {
                let __a = pSprt.wrapping_add(0x28 /* SPRT_UV::Wh */);
                let __v = (((rt::div_s32(
                    (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(12i32),
                    16i32,
                ))
                .wrapping_shl(4u32)
                    | 0x300000i32) as u32);
                m.w_u32(__a, __v);
            }
            m.w_u32(pSprt.wrapping_add(0x18 /* SPRT_UV::Uv0 */), 0x1e00030u32);
            m.w_u32(pSprt.wrapping_add(0x1c /* SPRT_UV::Uv1 */), 0x2300050u32);
            {
                let __a = pSprt.wrapping_add(off!(SPRT_UV, pTex_handle));
                let __v = m.r_u32(0x4ff8d0u32);
                m.w_u32(__a, __v);
            }
            m.w_u16(pSprt.wrapping_add(off!(SPRT_UV, Pix_no)), 0u16);
            m.w_u16(pSprt.wrapping_add(off!(SPRT_UV, Clut_no)), 0u16);
            {
                let __t61 = pSprt.wrapping_add(off!(SPRT_UV, Attribute));
                {
                    let __a = __t61;
                    let __v = (m.r_u32(__t61) | 0x32000u32);
                    m.w_u32(__a, __v);
                }
            }
            m.w_u8(pSprt.wrapping_add(off!(SPRT_UV, Fix)), 64u8);
            {
                let __t62: u32 = 0x4f0800u32;
                let __t63: u32 = pSprt;
                let __t64: u32 = 1u32;
                {
                    let _ = m.call(
                        0x1378e0,
                        &[rt::sx(__t62), rt::sx(__t63), rt::sx(__t64)],
                        &[],
                    );
                }
            };
            m.w_u32(0x4ecd3cu32, pSprt.wrapping_add(0x30));
        }
        keep_total_size = 0i32;
        number = (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mDisp_salvo))) as u32);
        i = 0u8;
        'l0: loop {
            m.step();
            if !((i as i32) < 5i32) {
                break;
            }
            keep_total_size = keep_total_size.wrapping_add(
                (m.r_u8((fp + 0x10).wrapping_add(((rt::rem_u32(number, 10u32) as u8) as u32)))
                    as i32)
                    .wrapping_sub(
                        (m.r_i8(
                            (fp + 0x28).wrapping_add(((rt::rem_u32(number, 10u32) as u8) as u32)),
                        ) as i32),
                    ),
            );
            if !({
                number = rt::div_u32(number, 10u32);
                let __t65: u32 = number;
                __t65
            } != 0)
            {
                break 'l0;
            }
            i = ((i as i32).wrapping_add(1i32) as u8);
        }
        let _ = {
            let __t66: u32 = 0x4ffb00u32;
            let __t67: u32 = (fp + 0);
            let __t68: u32 = 25u32;
            let __t69: u32 = 0u32;
            let __t70: i32 = (-1i32);
            (m.call(
                0x334a40,
                &[
                    rt::sx(__t66),
                    rt::sx(__t67),
                    rt::sx(__t68),
                    rt::sx(__t69),
                    __t70 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        {
            let __a = (fp + 0).wrapping_add(8);
            let __v = rt::div_s32(
                (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(10i32),
                16i32,
            );
            m.w_i32(__a, __v);
        }
        str_pos_x = 0x200i32
            .wrapping_sub((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei))) as i32));
        if (str_pos_x.wrapping_add(keep_total_size) < 0x1bfi32) {
            str_pos_x = 0x1bfi32.wrapping_sub(keep_total_size);
        }
        number = (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mDisp_salvo))) as u32);
        total_size = 0u8;
        skip_flag = 1u8;
        if (number >= 0x186a0u32) {
            number = 0x1869fu32;
        }
        disp_number = (rt::div_u32(number, 0x2710u32) as u8);
        if ((disp_number as i32) != 0i32) {
            skip_flag = 0u8;
            if ((disp_number as i32) >= 10i32) {
                disp_number = 9u8;
            }
            disp_id = ((if ((disp_number as i32) == 0i32) {
                45i32
            } else {
                (disp_number as i32).wrapping_add(35i32)
            }) as u8);
            let _ = {
                let __t71: u32 = 0x4ffb00u32;
                let __t72: u32 = (disp_id as u32);
                let __t73: u32 = 20u32;
                let __t74: i32 = (str_pos_x.wrapping_add((total_size as i32))).wrapping_shl(4u32);
                let __t75: i32 = (((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32)))
                    as i32)
                    .wrapping_add(184i32))
                .wrapping_add(test_y_hosei))
                .wrapping_shl(5u32);
                let __t76: i32 = 0xfffff9i32;
                let __t77: i32 = 2i32;
                let __t78: u32 = 0x807f7f7fu32;
                let __t79: i32 = 0x130i32;
                let __t80: i32 = 0x130i32;
                let __t81: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t71),
                        rt::sx(__t72),
                        rt::sx(__t73),
                        __t74 as i64 as u64,
                        __t75 as i64 as u64,
                        __t76 as i64 as u64,
                        __t77 as i64 as u64,
                        rt::sx(__t78),
                        __t79 as i64 as u64,
                        __t80 as i64 as u64,
                        __t81 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            total_size = ((total_size as i32).wrapping_add(
                (((m.r_u8((fp + 0x10).wrapping_add((disp_number as u32))) as i32)
                    .wrapping_sub((m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32))
                    as u8) as i32),
            ) as u8);
        }
        disp_number = (rt::rem_u32(rt::div_u32(number, 0x3e8u32), 10u32) as u8);
        if (!(skip_flag != 0) || ((disp_number as i32) != 0i32)) {
            skip_flag = 0u8;
            disp_id = ((if ((disp_number as i32) == 0i32) {
                45i32
            } else {
                (disp_number as i32).wrapping_add(35i32)
            }) as u8);
            let _ = {
                let __t82: u32 = 0x4ffb00u32;
                let __t83: u32 = (disp_id as u32);
                let __t84: u32 = 20u32;
                let __t85: i32 = (str_pos_x.wrapping_add((total_size as i32))).wrapping_shl(4u32);
                let __t86: i32 = (((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32)))
                    as i32)
                    .wrapping_add(184i32))
                .wrapping_add(test_y_hosei))
                .wrapping_shl(5u32);
                let __t87: i32 = 0xfffff9i32;
                let __t88: i32 = 2i32;
                let __t89: u32 = 0x807f7f7fu32;
                let __t90: i32 = 0x130i32;
                let __t91: i32 = 0x130i32;
                let __t92: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t82),
                        rt::sx(__t83),
                        rt::sx(__t84),
                        __t85 as i64 as u64,
                        __t86 as i64 as u64,
                        __t87 as i64 as u64,
                        __t88 as i64 as u64,
                        rt::sx(__t89),
                        __t90 as i64 as u64,
                        __t91 as i64 as u64,
                        __t92 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            total_size = ((total_size as i32).wrapping_add(
                (((m.r_u8((fp + 0x10).wrapping_add((disp_number as u32))) as i32)
                    .wrapping_sub((m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32))
                    as u8) as i32),
            ) as u8);
        }
        disp_number = (rt::rem_u32(rt::div_u32(number, 100u32), 10u32) as u8);
        if (!(skip_flag != 0) || ((disp_number as i32) != 0i32)) {
            skip_flag = 0u8;
            disp_id = ((if ((disp_number as i32) == 0i32) {
                45i32
            } else {
                (disp_number as i32).wrapping_add(35i32)
            }) as u8);
            let _ = {
                let __t93: u32 = 0x4ffb00u32;
                let __t94: u32 = (disp_id as u32);
                let __t95: u32 = 20u32;
                let __t96: i32 = (str_pos_x.wrapping_add((total_size as i32))).wrapping_shl(4u32);
                let __t97: i32 = (((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32)))
                    as i32)
                    .wrapping_add(184i32))
                .wrapping_add(test_y_hosei))
                .wrapping_shl(5u32);
                let __t98: i32 = 0xfffff9i32;
                let __t99: i32 = 2i32;
                let __t100: u32 = 0x807f7f7fu32;
                let __t101: i32 = 0x130i32;
                let __t102: i32 = 0x130i32;
                let __t103: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t93),
                        rt::sx(__t94),
                        rt::sx(__t95),
                        __t96 as i64 as u64,
                        __t97 as i64 as u64,
                        __t98 as i64 as u64,
                        __t99 as i64 as u64,
                        rt::sx(__t100),
                        __t101 as i64 as u64,
                        __t102 as i64 as u64,
                        __t103 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            total_size = ((total_size as i32).wrapping_add(
                (((m.r_u8((fp + 0x10).wrapping_add((disp_number as u32))) as i32)
                    .wrapping_sub((m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32))
                    as u8) as i32),
            ) as u8);
        }
        disp_number = (rt::rem_u32(rt::div_u32(number, 10u32), 10u32) as u8);
        if (!(skip_flag != 0) || ((disp_number as i32) != 0i32)) {
            skip_flag = 0u8;
            disp_id = ((if ((disp_number as i32) == 0i32) {
                45i32
            } else {
                (disp_number as i32).wrapping_add(35i32)
            }) as u8);
            let _ = {
                let __t104: u32 = 0x4ffb00u32;
                let __t105: u32 = (disp_id as u32);
                let __t106: u32 = 20u32;
                let __t107: i32 = (str_pos_x.wrapping_add((total_size as i32))).wrapping_shl(4u32);
                let __t108: i32 = (((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32)))
                    as i32)
                    .wrapping_add(184i32))
                .wrapping_add(test_y_hosei))
                .wrapping_shl(5u32);
                let __t109: i32 = 0xfffff9i32;
                let __t110: i32 = 2i32;
                let __t111: u32 = 0x807f7f7fu32;
                let __t112: i32 = 0x130i32;
                let __t113: i32 = 0x130i32;
                let __t114: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t104),
                        rt::sx(__t105),
                        rt::sx(__t106),
                        __t107 as i64 as u64,
                        __t108 as i64 as u64,
                        __t109 as i64 as u64,
                        __t110 as i64 as u64,
                        rt::sx(__t111),
                        __t112 as i64 as u64,
                        __t113 as i64 as u64,
                        __t114 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            total_size = ((total_size as i32).wrapping_add(
                (((m.r_u8((fp + 0x10).wrapping_add((disp_number as u32))) as i32)
                    .wrapping_sub((m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32))
                    as u8) as i32),
            ) as u8);
        }
        disp_number = (rt::rem_u32(number, 10u32) as u8);
        disp_id = ((if ((disp_number as i32) == 0i32) {
            45i32
        } else {
            (disp_number as i32).wrapping_add(35i32)
        }) as u8);
        let _ = {
            let __t115: u32 = 0x4ffb00u32;
            let __t116: u32 = (disp_id as u32);
            let __t117: u32 = 20u32;
            let __t118: i32 = (str_pos_x.wrapping_add((total_size as i32))).wrapping_shl(4u32);
            let __t119: i32 = (((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32))) as i32)
                .wrapping_add(184i32))
            .wrapping_add(test_y_hosei))
            .wrapping_shl(5u32);
            let __t120: i32 = 0xfffff9i32;
            let __t121: i32 = 2i32;
            let __t122: u32 = 0x807f7f7fu32;
            let __t123: i32 = 0x130i32;
            let __t124: i32 = 0x130i32;
            let __t125: u16 = 0u16;
            (m.call(
                0x334c00,
                &[
                    rt::sx(__t115),
                    rt::sx(__t116),
                    rt::sx(__t117),
                    __t118 as i64 as u64,
                    __t119 as i64 as u64,
                    __t120 as i64 as u64,
                    __t121 as i64 as u64,
                    rt::sx(__t122),
                    __t123 as i64 as u64,
                    __t124 as i64 as u64,
                    __t125 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        total_size = ((total_size as i32).wrapping_add(
            (((m.r_u8((fp + 0x10).wrapping_add((disp_number as u32))) as i32)
                .wrapping_sub((m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32))
                as u8) as i32),
        ) as u8);
        {
            pSprt = m.r_u32(0x4ecd3cu32);
            m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Tag)), 0x80000000u32);
            m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Attribute)), 0x20280356u32);
            m.w_u32(pSprt.wrapping_add(8 /* SPRT_UV::Rgba */), 0x404f4f4fu32);
            {
                let __a = pSprt.wrapping_add(0x20 /* SPRT_UV::Xy0 */);
                let __v = ((((str_pos_x.wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32)
                    | (((((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32))) as i32)
                        .wrapping_add(184i32))
                    .wrapping_add(test_y_hosei))
                    .wrapping_mul(2i32))
                    .wrapping_add(0xf25i32))
                    .wrapping_shl(19u32)) as u32);
                m.w_u32(__a, __v);
            }
            m.w_u32(pSprt.wrapping_add(off!(SPRT_UV, Z0)), 0xfffff9u32);
            m.w_u32(
                pSprt.wrapping_add(0x28 /* SPRT_UV::Wh */),
                ((((total_size as i32).wrapping_add(53i32)).wrapping_shl(4u32) | 0x300000i32)
                    as u32),
            );
            m.w_u32(pSprt.wrapping_add(0x18 /* SPRT_UV::Uv0 */), 0x1e00030u32);
            m.w_u32(pSprt.wrapping_add(0x1c /* SPRT_UV::Uv1 */), 0x2300050u32);
            {
                let __a = pSprt.wrapping_add(off!(SPRT_UV, pTex_handle));
                let __v = m.r_u32(0x4ff8d0u32);
                m.w_u32(__a, __v);
            }
            m.w_u16(pSprt.wrapping_add(off!(SPRT_UV, Pix_no)), 0u16);
            m.w_u16(pSprt.wrapping_add(off!(SPRT_UV, Clut_no)), 0u16);
            {
                let __t126 = pSprt.wrapping_add(off!(SPRT_UV, Attribute));
                {
                    let __a = __t126;
                    let __v = (m.r_u32(__t126) | 0x32000u32);
                    m.w_u32(__a, __v);
                }
            }
            m.w_u8(pSprt.wrapping_add(off!(SPRT_UV, Fix)), 64u8);
            {
                let __t127: u32 = 0x4f0800u32;
                let __t128: u32 = pSprt;
                let __t129: u32 = 1u32;
                {
                    let _ = m.call(
                        0x1378e0,
                        &[rt::sx(__t127), rt::sx(__t128), rt::sx(__t129)],
                        &[],
                    );
                }
            };
            m.w_u32(0x4ecd3cu32, pSprt.wrapping_add(0x30));
        }
        str_pos_x = 0x217i32
            .wrapping_sub((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei))) as i32));
        if (str_pos_x < 0x1dei32) {
            str_pos_x = 0x1dei32;
        }
        let _ = {
            let __t130: u32 = 0x4ffb00u32;
            let __t131: u32 = 25u32;
            let __t132: u32 = 20u32;
            let __t133: i32 = str_pos_x.wrapping_shl(4u32);
            let __t134: i32 = (test_y_hosei.wrapping_add(185i32)).wrapping_shl(5u32);
            let __t135: i32 = 0xfffff9i32;
            let __t136: i32 = 2i32;
            let __t137: u32 = 0x807f7f7fu32;
            let __t138: i32 = 160i32;
            let __t139: i32 = 160i32;
            let __t140: u16 = 0u16;
            (m.call(
                0x334c00,
                &[
                    rt::sx(__t130),
                    rt::sx(__t131),
                    rt::sx(__t132),
                    __t133 as i64 as u64,
                    __t134 as i64 as u64,
                    __t135 as i64 as u64,
                    __t136 as i64 as u64,
                    rt::sx(__t137),
                    __t138 as i64 as u64,
                    __t139 as i64 as u64,
                    __t140 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        if ((((((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32) & 0xf00i32)
            != 0)
            && (((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32) & 255i32)
                != 7i32))
            && (((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32) & 255i32)
                != 79i32))
            && (((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32) & 255i32)
                != 28i32))
        {
            let _ = {
                let __t141: u32 = 0x502a04u32;
                let __t142: u32 = (fp + 0);
                let __t143: u32 = 0x107u32;
                let __t144: u32 = 0u32;
                let __t145: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t141),
                        rt::sx(__t142),
                        rt::sx(__t143),
                        rt::sx(__t144),
                        __t145 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            str_pos_x = 0x200i32.wrapping_sub(
                (m.r_u16(this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei))) as i32),
            );
            if (str_pos_x
                < 0x1f6i32.wrapping_sub(rt::div_s32(
                    (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(12i32),
                    16i32,
                )))
            {
                str_pos_x = 0x1f6i32.wrapping_sub(rt::div_s32(
                    (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(12i32),
                    16i32,
                ));
            }
            let _ = {
                let __t146: u32 = 0x502a04u32;
                let __t147: u32 = 0x107u32;
                let __t148: u32 = 20u32;
                let __t149: i32 = str_pos_x.wrapping_shl(4u32);
                let __t150: i32 = (test_y_hosei.wrapping_add(196i32)).wrapping_shl(5u32);
                let __t151: i32 = 0xfffff9i32;
                let __t152: i32 = 2i32;
                let __t153: u32 = 0x80a04040u32;
                let __t154: i32 = 192i32;
                let __t155: i32 = 192i32;
                let __t156: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t146),
                        rt::sx(__t147),
                        rt::sx(__t148),
                        __t149 as i64 as u64,
                        __t150 as i64 as u64,
                        __t151 as i64 as u64,
                        __t152 as i64 as u64,
                        rt::sx(__t153),
                        __t154 as i64 as u64,
                        __t155 as i64 as u64,
                        __t156 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
        }
        if ((m.r_u8(this.wrapping_add(off!(classCOCKPIT, mSuper))) as i32) == 4i32) {
            let _ = {
                let __t157: u32 = 0x502a04u32;
                let __t158: u32 = (fp + 0);
                let __t159: u32 = 0x108u32;
                let __t160: u32 = 0u32;
                let __t161: i32 = (-1i32);
                (m.call(
                    0x334a40,
                    &[
                        rt::sx(__t157),
                        rt::sx(__t158),
                        rt::sx(__t159),
                        rt::sx(__t160),
                        __t161 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            str_pos_x = 0x200i32.wrapping_sub(
                (m.r_u16(this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei))) as i32),
            );
            if (str_pos_x
                < 0x1f6i32.wrapping_sub(rt::div_s32(
                    (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(12i32),
                    16i32,
                )))
            {
                str_pos_x = 0x1f6i32.wrapping_sub(rt::div_s32(
                    (m.r_i32((fp + 0).wrapping_add(8))).wrapping_mul(12i32),
                    16i32,
                ));
            }
            if (((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mSalvo_id))) as i32) & 0xf00i32)
                != 0)
            {
                let _ = {
                    let __t162: u32 = 0x502a04u32;
                    let __t163: u32 = 0x108u32;
                    let __t164: u32 = 20u32;
                    let __t165: i32 = str_pos_x.wrapping_shl(4u32);
                    let __t166: i32 = (test_y_hosei.wrapping_add(208i32)).wrapping_shl(5u32);
                    let __t167: i32 = 0xfffff9i32;
                    let __t168: i32 = 2i32;
                    let __t169: u32 = 0x802080c0u32;
                    let __t170: i32 = 192i32;
                    let __t171: i32 = 192i32;
                    let __t172: u16 = 0u16;
                    (m.call(
                        0x334c00,
                        &[
                            rt::sx(__t162),
                            rt::sx(__t163),
                            rt::sx(__t164),
                            __t165 as i64 as u64,
                            __t166 as i64 as u64,
                            __t167 as i64 as u64,
                            __t168 as i64 as u64,
                            rt::sx(__t169),
                            __t170 as i64 as u64,
                            __t171 as i64 as u64,
                            __t172 as u64,
                        ],
                        &[],
                    )
                    .0 as i32)
                };
            } else {
                let _ = {
                    let __t173: u32 = 0x502a04u32;
                    let __t174: u32 = 0x108u32;
                    let __t175: u32 = 20u32;
                    let __t176: i32 = str_pos_x.wrapping_shl(4u32);
                    let __t177: i32 = (test_y_hosei.wrapping_add(196i32)).wrapping_shl(5u32);
                    let __t178: i32 = 0xfffff9i32;
                    let __t179: i32 = 2i32;
                    let __t180: u32 = 0x802080c0u32;
                    let __t181: i32 = 192i32;
                    let __t182: i32 = 192i32;
                    let __t183: u16 = 0u16;
                    (m.call(
                        0x334c00,
                        &[
                            rt::sx(__t173),
                            rt::sx(__t174),
                            rt::sx(__t175),
                            __t176 as i64 as u64,
                            __t177 as i64 as u64,
                            __t178 as i64 as u64,
                            __t179 as i64 as u64,
                            rt::sx(__t180),
                            __t181 as i64 as u64,
                            __t182 as i64 as u64,
                            __t183 as u64,
                        ],
                        &[],
                    )
                    .0 as i32)
                };
            }
        }
        {
            let __t184 = this.wrapping_add(off!(classCOCKPIT, mDisp_x_hosei));
            {
                let __a = __t184;
                let __v = ((m.r_u16(__t184) as i32).wrapping_add(12i32) as u16);
                m.w_u16(__a, __v);
            }
        }
        if (!((m.r_u32(0x4ea170u32) & 0x8000u32) != 0)
            && (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mSalvo_disp_timer))) > 0i32))
        {
            {
                let __t185 = this.wrapping_add(off!(classCOCKPIT, mSalvo_disp_timer));
                {
                    let __a = __t185;
                    let __v = (m.r_i32(__t185)).wrapping_sub(1i32);
                    m.w_i32(__a, __v);
                }
            }
        }
    } else {
        m.w_u8(this.wrapping_add(off!(classCOCKPIT, mSuper)), 0u8);
    }
    if (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mAppeal_disp_timer))) > 0i32) {
        let _ = {
            let __t186: u32 = this;
            let __t187: u8 = 7u8;
            let __t188: u8 = 1u8;
            (m.call(
                0x2064f0,
                &[rt::sx(__t186), __t187 as u64, __t188 as u64],
                &[],
            )
            .0 as i32)
        };
    }
    if ((((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mProduct_salvo_id))) as i32) != 0xffffi32)
        && ((m.r_u16(this.wrapping_add(off!(classCOCKPIT, mProduct_salvo_id))) as i32) != 7i32))
        && (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mProduct_salvo_timer))) > 0i32))
    {
        if !(({
            let __t189: u32 = this;
            let __t190: u8 =
                (m.r_u16(this.wrapping_add(off!(classCOCKPIT, mProduct_salvo_id))) as u8);
            let __t191: u8 = 0u8;
            (m.call(
                0x2064f0,
                &[rt::sx(__t189), __t190 as u64, __t191 as u64],
                &[],
            )
            .0 as i32)
        } as u8)
            != 0)
        {
            m.w_u16(
                this.wrapping_add(off!(classCOCKPIT, mProduct_salvo_id)),
                0xffffu16,
            );
        }
    }
    let _ = {
        let __t192: u32 = 0x4ffb00u32;
        let __t193: u32 = 98u32;
        let __t194: u32 = 20u32;
        let __t195: i32 = 0x1430i32;
        let __t196: i32 = 0x1a80i32;
        let __t197: i32 = 0xfffff9i32;
        let __t198: i32 = 2i32;
        let __t199: u32 = 0x807f7f7fu32;
        let __t200: i32 = 0x100i32;
        let __t201: i32 = 0x100i32;
        let __t202: u16 = 0u16;
        (m.call(
            0x334c00,
            &[
                rt::sx(__t192),
                rt::sx(__t193),
                rt::sx(__t194),
                __t195 as i64 as u64,
                __t196 as i64 as u64,
                __t197 as i64 as u64,
                __t198 as i64 as u64,
                rt::sx(__t199),
                __t200 as i64 as u64,
                __t201 as i64 as u64,
                __t202 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    number = (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mDisp_total_salvo))) as u32);
    total_size = 0u8;
    if (number >= 0xf4240u32) {
        number = 0xf423fu32;
    }
    i = 0u8;
    'l0: loop {
        m.step();
        if !((i as i32) < 6i32) {
            break;
        }
        disp_number = (rt::rem_u32(number, 10u32) as u8);
        disp_id = ((if ((disp_number as i32) == 0i32) {
            45i32
        } else {
            (disp_number as i32).wrapping_add(35i32)
        }) as u8);
        let _ = {
            let __t203: u32 = 0x4ffb00u32;
            let __t204: u32 = (disp_id as u32);
            let __t205: u32 = 20u32;
            let __t206: i32 = ((0x1aci32.wrapping_sub((total_size as i32)))
                .wrapping_add((m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32)))
            .wrapping_shl(4u32);
            let __t207: i32 = ((m.r_u8((fp + 0x1c).wrapping_add((disp_number as u32))) as i32)
                .wrapping_add(211i32))
            .wrapping_shl(5u32);
            let __t208: i32 = 0xfffff9i32;
            let __t209: i32 = 2i32;
            let __t210: u32 = 0x807f7f7fu32;
            let __t211: i32 = 0x130i32;
            let __t212: i32 = 0x130i32;
            let __t213: u16 = 0u16;
            (m.call(
                0x334c00,
                &[
                    rt::sx(__t203),
                    rt::sx(__t204),
                    rt::sx(__t205),
                    __t206 as i64 as u64,
                    __t207 as i64 as u64,
                    __t208 as i64 as u64,
                    __t209 as i64 as u64,
                    rt::sx(__t210),
                    __t211 as i64 as u64,
                    __t212 as i64 as u64,
                    __t213 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        total_size = ((total_size as i32).wrapping_add(
            (((m.r_u8((fp + 0x10).wrapping_add((disp_number as u32))) as i32)
                .wrapping_sub((m.r_i8((fp + 0x28).wrapping_add((disp_number as u32))) as i32))
                as u8) as i32),
        ) as u8);
        if !({
            number = rt::div_u32(number, 10u32);
            let __t214: u32 = number;
            __t214
        } != 0)
        {
            break 'l0;
        }
        i = ((i as i32).wrapping_add(1i32) as u8);
    }
    let _ = {
        let __t215: u32 = 0x4ffb00u32;
        let __t216: u32 = 25u32;
        let __t217: u32 = 20u32;
        let __t218: i32 = 0x1db0i32;
        let __t219: i32 = 0x1a60i32;
        let __t220: i32 = 0xfffff9i32;
        let __t221: i32 = 2i32;
        let __t222: u32 = 0x807f7f7fu32;
        let __t223: i32 = 160i32;
        let __t224: i32 = 160i32;
        let __t225: u16 = 0u16;
        (m.call(
            0x334c00,
            &[
                rt::sx(__t215),
                rt::sx(__t216),
                rt::sx(__t217),
                __t218 as i64 as u64,
                __t219 as i64 as u64,
                __t220 as i64 as u64,
                __t221 as i64 as u64,
                rt::sx(__t222),
                __t223 as i64 as u64,
                __t224 as i64 as u64,
                __t225 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    if ((((m.r_u8(pPl.wrapping_add(2 /* classPLAYER::mId */)) as i32) != 3i32)
        && ((m.r_u8(pPl.wrapping_add(2 /* classPLAYER::mId */)) as i32) != 10i32))
        && (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_max))) >= 100i32))
    {
        pPg = {
            let __t226: u32 = 0x4ea140u32;
            let __t227: u32 = 144u32;
            (m.call(0x1e8f00, &[rt::sx(__t226), rt::sx(__t227)], &[]).0 as u32)
        };
        if (pPg != 0) {
            meter = m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter)));
            if (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_max))) < meter) {
                meter = m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_max)));
            }
            if ((m.r_u8(0x4b1c48u32) as i32) == 1i32) {
                {
                    let __a = 0x4b1c44u32;
                    let __v = ((m.r_u8(0x4b1c44u32) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
                if ((m.r_u8(0x4b1c44u32) as i32) < 30i32) {
                    let _ = {
                        let __t228: u32 = 0x502a04u32;
                        let __t229: u32 = 0x103u32;
                        let __t230: u32 = 20u32;
                        let __t231: i32 = 0xa50i32;
                        let __t232: i32 = 0x1720i32;
                        let __t233: i32 = 0xfffff9i32;
                        let __t234: i32 = 3i32;
                        let __t235: u32 = 0x807f7f7fu32;
                        let __t236: i32 = 0x100i32;
                        let __t237: i32 = 0x100i32;
                        let __t238: u16 = 0u16;
                        (m.call(
                            0x334c00,
                            &[
                                rt::sx(__t228),
                                rt::sx(__t229),
                                rt::sx(__t230),
                                __t231 as i64 as u64,
                                __t232 as i64 as u64,
                                __t233 as i64 as u64,
                                __t234 as i64 as u64,
                                rt::sx(__t235),
                                __t236 as i64 as u64,
                                __t237 as i64 as u64,
                                __t238 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    let _ = {
                        let __t239: u32 = 0x4ffb00u32;
                        let __t240: u32 = 19u32;
                        let __t241: u32 = 20u32;
                        let __t242: i32 = 0xf50i32;
                        let __t243: i32 = 0x18a0i32;
                        let __t244: i32 = 0xfffff9i32;
                        let __t245: i32 = 3i32;
                        let __t246: u32 = 0x807f7f7fu32;
                        let __t247: i32 = 0x100i32;
                        let __t248: i32 = 0x100i32;
                        let __t249: u16 = 0u16;
                        (m.call(
                            0x334c00,
                            &[
                                rt::sx(__t239),
                                rt::sx(__t240),
                                rt::sx(__t241),
                                __t242 as i64 as u64,
                                __t243 as i64 as u64,
                                __t244 as i64 as u64,
                                __t245 as i64 as u64,
                                rt::sx(__t246),
                                __t247 as i64 as u64,
                                __t248 as i64 as u64,
                                __t249 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    let _ = {
                        let __t250: u32 = 0x500aacu32;
                        let __t251: u32 = 0x12bu32;
                        let __t252: u32 = 20u32;
                        let __t253: i32 = 0xfe0i32;
                        let __t254: i32 = 0x18a0i32;
                        let __t255: i32 = 0xfffff9i32;
                        let __t256: i32 = 3i32;
                        let __t257: u32 = 0x807f7f7fu32;
                        let __t258: i32 = 0x100i32;
                        let __t259: i32 = 0x100i32;
                        let __t260: u16 = 0u16;
                        (m.call(
                            0x334c00,
                            &[
                                rt::sx(__t250),
                                rt::sx(__t251),
                                rt::sx(__t252),
                                __t253 as i64 as u64,
                                __t254 as i64 as u64,
                                __t255 as i64 as u64,
                                __t256 as i64 as u64,
                                rt::sx(__t257),
                                __t258 as i64 as u64,
                                __t259 as i64 as u64,
                                __t260 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    let _ = {
                        let __t261: u32 = 0x4ffb00u32;
                        let __t262: u32 = 21u32;
                        let __t263: u32 = 20u32;
                        let __t264: i32 = 0x1150i32;
                        let __t265: i32 = 0x18a0i32;
                        let __t266: i32 = 0xfffff9i32;
                        let __t267: i32 = 3i32;
                        let __t268: u32 = 0x807f7f7fu32;
                        let __t269: i32 = 0x100i32;
                        let __t270: i32 = 0x100i32;
                        let __t271: u16 = 0u16;
                        (m.call(
                            0x334c00,
                            &[
                                rt::sx(__t261),
                                rt::sx(__t262),
                                rt::sx(__t263),
                                __t264 as i64 as u64,
                                __t265 as i64 as u64,
                                __t266 as i64 as u64,
                                __t267 as i64 as u64,
                                rt::sx(__t268),
                                __t269 as i64 as u64,
                                __t270 as i64 as u64,
                                __t271 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                } else {
                    if ((m.r_u8(0x4b1c44u32) as i32) > 60i32) {
                        m.w_u8(0x4b1c44u32, 0u8);
                    }
                }
            }
            let _ = {
                let __t272: u32 = 0x4ffb00u32;
                let __t273: u32 = 9u32;
                let __t274: u32 = 20u32;
                let __t275: i32 = 0x1990i32;
                let __t276: i32 = 0x1660i32;
                let __t277: i32 = 0xfffff9i32;
                let __t278: i32 = 2i32;
                let __t279: u32 = 0x807f7f7fu32;
                let __t280: i32 = 0x100i32;
                let __t281: i32 = 0x100i32;
                let __t282: u16 = 0u16;
                (m.call(
                    0x334c00,
                    &[
                        rt::sx(__t272),
                        rt::sx(__t273),
                        rt::sx(__t274),
                        __t275 as i64 as u64,
                        __t276 as i64 as u64,
                        __t277 as i64 as u64,
                        __t278 as i64 as u64,
                        rt::sx(__t279),
                        __t280 as i64 as u64,
                        __t281 as i64 as u64,
                        __t282 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            if !(m.r_u8(0x4ff574u32) != 0) {
                w0 = (rt::div_s32(
                    meter.wrapping_mul(136i32),
                    m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_max))),
                ) as i16);
                w0 = ((w0 as i32).wrapping_add(
                    (((({
                        {
                            let __a = 0x4ec270u32;
                            let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32))
                                .wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32)))
                            .wrapping_add(1u32)
                                ^ 0x873ca9e5u32);
                            m.w_u32(__a, __v);
                        }
                        let __t283: u32 = m.r_u32(0x4ec270u32);
                        __t283
                    })
                    .wrapping_shr(9u32)
                        & 7u32)
                        .wrapping_sub(3u32) as i16) as i32),
                ) as i16);
                if ((w0 as i32) < 0i32) {
                    w0 = 0i16;
                }
            } else {
                w0 = (rt::div_s32(
                    meter.wrapping_mul(142i32),
                    m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_max))),
                ) as i16);
            }
            meter = (w0 as i32);
            m.w_u32(pPg.wrapping_add(off!(POLY_FT4_UV, Tag)), 0x80000000u32);
            m.w_u32(
                pPg.wrapping_add(off!(POLY_FT4_UV, Attribute)),
                0x44380354u32,
            );
            {
                let __a = pPg.wrapping_add(off!(POLY_FT4_UV, pTex_handle));
                let __v = {
                    let __t284: u32 = 0x4ecd50u32;
                    let __t285: u8 = 1u8;
                    let __t286: u32 = 18u32;
                    (m.call(
                        0x12f0a0,
                        &[rt::sx(__t284), __t285 as u64, rt::sx(__t286)],
                        &[],
                    )
                    .0 as u32)
                };
                m.w_u32(__a, __v);
            }
            m.w_u16(pPg.wrapping_add(off!(POLY_FT4_UV, Pix_no)), 1u16);
            m.w_u16(pPg.wrapping_add(off!(POLY_FT4_UV, Clut_no)), 0u16);
            m.w_u32(pPg.wrapping_add(0x18 /* POLY_FT4_UV::Uv0 */), 0x4800000u32);
            m.w_u32(
                pPg.wrapping_add(0x1c /* POLY_FT4_UV::Uv1 */),
                ((meter.wrapping_shl(4u32) | 0x4800000i32) as u32),
            );
            m.w_u32(pPg.wrapping_add(0x30 /* POLY_FT4_UV::Uv2 */), 0x8000000u32);
            m.w_u32(
                pPg.wrapping_add(0x34 /* POLY_FT4_UV::Uv3 */),
                ((meter.wrapping_shl(4u32) | 0x8000000i32) as u32),
            );
            {
                let __t287 = pPg.wrapping_add(off!(POLY_FT4_UV, Attribute));
                {
                    let __a = __t287;
                    let __v = (m.r_u32(__t287) | 0x32000u32);
                    m.w_u32(__a, __v);
                }
            }
            m.w_u8(pPg.wrapping_add(off!(POLY_FT4_UV, Fix)), 127u8);
            {
                let __a = pPg.wrapping_add(8 /* POLY_FT4_UV::Rgba */);
                let __v = (m.r_i32(this.wrapping_add(off!(classCOCKPIT, mMeter_rgba))) as u32);
                m.w_u32(__a, __v);
            }
            m.w_u32(pPg.wrapping_add(0x20 /* POLY_FT4_UV::Xy0 */), 0x83a885c0u32);
            m.w_u32(pPg.wrapping_add(off!(POLY_FT4_UV, Z0)), 0xfffff9u32);
            m.w_u32(
                pPg.wrapping_add(0x28 /* POLY_FT4_UV::Xy1 */),
                ((((((meter.wrapping_add(0x15ci32) as i16) as i32).wrapping_add(0x700i32))
                    .wrapping_shl(4u32)
                    & 0xffffi32) as u32)
                    | 0x83a80000u32),
            );
            m.w_u32(pPg.wrapping_add(off!(POLY_FT4_UV, Z1)), 0xfffff9u32);
            m.w_u32(pPg.wrapping_add(0x38 /* POLY_FT4_UV::Xy2 */), 0x856885c0u32);
            m.w_u32(pPg.wrapping_add(off!(POLY_FT4_UV, Z2)), 0xfffff9u32);
            m.w_u32(
                pPg.wrapping_add(0x40 /* POLY_FT4_UV::Xy3 */),
                ((((((meter.wrapping_add(0x15ci32) as i16) as i32).wrapping_add(0x700i32))
                    .wrapping_shl(4u32)
                    & 0xffffi32) as u32)
                    | 0x85680000u32),
            );
            m.w_u32(pPg.wrapping_add(off!(POLY_FT4_UV, Z3)), 0xfffff9u32);
            {
                let __t288: u32 = 0x4f0800u32;
                let __t289: u32 = pPg;
                let __t290: u32 = 2u32;
                {
                    let _ = m.call(
                        0x1378e0,
                        &[rt::sx(__t288), rt::sx(__t289), rt::sx(__t290)],
                        &[],
                    );
                }
            };
        }
        if ((m.r_i16(0x560414u32) as i32) > 0i32) {
            pPg_2 = {
                let __t291: u32 = 0x4ea140u32;
                let __t292: u32 = 48u32;
                (m.call(0x1e8f00, &[rt::sx(__t291), rt::sx(__t292)], &[]).0 as u32)
            };
            if (pPg_2 != 0) {
                x1 = ((rt::div_s32(
                    ({
                        let __t293: u32 = 0x55fd00u32;
                        level_disp_trans_207490__salvo_check_chain_timer_get(m, __t293)
                    } as i32)
                        .wrapping_mul(100i32),
                    ({
                        let __t294: u32 = 0x55fd00u32;
                        (m.call(0x3affb0, &[rt::sx(__t294)], &[]).0 as i16)
                    } as i32),
                ))
                .wrapping_add(0x155i32) as i16);
                m.w_u32(pPg_2.wrapping_add(off!(POLY_F4, Tag)), 0x80000000u32);
                m.w_u32(pPg_2.wrapping_add(off!(POLY_F4, Attribute)), 0x34200244u32);
                {
                    let __t295 = pPg_2.wrapping_add(off!(POLY_F4, Attribute));
                    {
                        let __a = __t295;
                        let __v = (m.r_u32(__t295) | 0x32000u32);
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u8(pPg_2.wrapping_add(off!(POLY_F4, Fix)), 128u8);
                m.w_u32(pPg_2.wrapping_add(8 /* POLY_F4::Rgba */), 0x7f7f0f0fu32);
                m.w_u32(pPg_2.wrapping_add(0x10 /* POLY_F4::Xy0 */), 0x85888550u32);
                m.w_u32(pPg_2.wrapping_add(off!(POLY_F4, Z0)), 0xfffff9u32);
                m.w_u32(
                    pPg_2.wrapping_add(0x18 /* POLY_F4::Xy1 */),
                    (((((x1 as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32)
                        as u32)
                        | 0x85880000u32),
                );
                m.w_u32(pPg_2.wrapping_add(off!(POLY_F4, Z1)), 0xfffff9u32);
                m.w_u32(pPg_2.wrapping_add(0x20 /* POLY_F4::Xy2 */), 0x85a88550u32);
                m.w_u32(pPg_2.wrapping_add(off!(POLY_F4, Z2)), 0xfffff9u32);
                m.w_u32(
                    pPg_2.wrapping_add(0x28 /* POLY_F4::Xy3 */),
                    (((((x1 as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32)
                        as u32)
                        | 0x85a80000u32),
                );
                m.w_u32(pPg_2.wrapping_add(off!(POLY_F4, Z3)), 0xfffff9u32);
                {
                    let __t296: u32 = 0x4f0800u32;
                    let __t297: u32 = pPg_2;
                    let __t298: u32 = 2u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t296), rt::sx(__t297), rt::sx(__t298)],
                            &[],
                        );
                    }
                };
            }
        }
    }
    {
        pReg = {
            let __t299: u32 = 0x4ea140u32;
            let __t300: u32 = 4u32;
            (m.call(0x1e8f00, &[rt::sx(__t299), rt::sx(__t300)], &[]).0 as u32)
        };
        m.w_u32(pReg.wrapping_add(off!(REG, Tag)), 0x80000000u32);
        m.w_u32(pReg.wrapping_add(off!(REG, Attribute)), 0x4100048u32);
        m.w_u64(pReg.wrapping_add(off!(REG, Reg)), 0x5020bu64);
        {
            let __t301: u32 = 0x4f0800u32;
            let __t302: u32 = pReg;
            let __t303: u32 = 2u32;
            {
                let _ = m.call(
                    0x1378e0,
                    &[rt::sx(__t301), rt::sx(__t302), rt::sx(__t303)],
                    &[],
                );
            }
        };
    }
    {
        let __r = 0i32;
        m.leave(fp);
        return __r;
    }
}

fn level_disp_trans_207490__salvo_check_chain_timer_get(m: &mut Mem<'_>, this: u32) -> i16 {
    return m.r_i16(this.wrapping_add(off!(classSALVO_CHECK, mChain_timer)));
}

fn level_disp_trans_207490__get_lang(m: &mut Mem<'_>) -> i32 {
    if !(m.r_u8(0x55140fu32) != 0) {
        return (if ((m.r_u8(0x551404u32) as i32) == 2i32) {
            1i32
        } else {
            (m.r_u8(0x551404u32) as i32)
        });
    }
    return 2i32;
}

pub(super) fn run_207490(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(level_disp_trans_207490_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::POLY_F4, Attribute) == 0x4);
    assert!(core::mem::offset_of!(sor_types::POLY_F4, Fix) == 0xf);
    assert!(core::mem::offset_of!(sor_types::POLY_F4, Tag) == 0x0);
    assert!(core::mem::offset_of!(sor_types::POLY_F4, Z0) == 0x14);
    assert!(core::mem::offset_of!(sor_types::POLY_F4, Z1) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::POLY_F4, Z2) == 0x24);
    assert!(core::mem::offset_of!(sor_types::POLY_F4, Z3) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Attribute) == 0x4);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Clut_no) == 0x16);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Fix) == 0xf);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Pix_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Tag) == 0x0);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Z0) == 0x24);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Z1) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Z2) == 0x3c);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, Z3) == 0x44);
    assert!(core::mem::offset_of!(sor_types::POLY_FT4_UV, pTex_handle) == 0x10);
    assert!(core::mem::offset_of!(sor_types::REG, Attribute) == 0x4);
    assert!(core::mem::offset_of!(sor_types::REG, Reg) == 0x8);
    assert!(core::mem::offset_of!(sor_types::REG, Tag) == 0x0);
    assert!(core::mem::offset_of!(sor_types::SPRT_UV, Attribute) == 0x4);
    assert!(core::mem::offset_of!(sor_types::SPRT_UV, Clut_no) == 0x16);
    assert!(core::mem::offset_of!(sor_types::SPRT_UV, Fix) == 0xf);
    assert!(core::mem::offset_of!(sor_types::SPRT_UV, Pix_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::SPRT_UV, Tag) == 0x0);
    assert!(core::mem::offset_of!(sor_types::SPRT_UV, Z0) == 0x24);
    assert!(core::mem::offset_of!(sor_types::SPRT_UV, pTex_handle) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mAppeal_disp_timer) == 0x4440);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mDisp_combo) == 0x4450);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mDisp_salvo) == 0x444c);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mDisp_total_salvo) == 0x4448);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mDisp_x_hosei) == 0x4494);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mMeter) == 0x4458);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mMeter_brink_timer) == 0x4464);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mMeter_max) == 0x445c);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mMeter_rgba) == 0x4460);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mProduct_salvo_id) == 0x4436);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mProduct_salvo_timer) == 0x4438);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mSalvo_disp_timer) == 0x443c);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mSalvo_id) == 0x4434);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mSuper) == 0x4496);
    assert!(core::mem::offset_of!(sor_types::classSALVO_CHECK, mChain_timer) == 0x714);
};

/// `classCOCKPIT::entry` at `0x20c230` (2920 bytes), from `c_cockpit/20c230_entry.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn entry_20c230(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    entry_20c230_body(&mut m, this)
}

fn entry_20c230_body(m: &mut Mem<'_>, this: u32) {
    let mut pReg: u32 = 0u32;
    let mut i: u8 = 0u8;
    let mut item_id: u32 = 0u32;
    let mut icon_id: u32 = 0u32;
    let mut pPl: u32 = 0u32;
    let mut pChr: u32 = 0u32;
    let mut disp_flg: u8 = 0u8;
    let mut pWeapon: u32 = 0u32;
    let mut pObj: u32 = 0u32;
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
    if !(pPl != 0) {
        return;
    }
    {
        pReg = m.r_u32(0x4ecd3cu32);
        m.w_u32(pReg /* REG::m0 */, 0x80000000u32);
        m.w_u32(pReg.wrapping_add(4 /* REG::m4 */), 0x4100047u32);
        m.w_u64(pReg.wrapping_add(8 /* REG::m8 */), 0x517fdu64);
        {
            let __t4: u32 = 0x4f0800u32;
            let __t5: u32 = pReg;
            let __t6: u32 = 6u32;
            {
                let _ = m.call(0x1378e0, &[rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[]);
            }
        };
        m.w_u32(0x4ecd3cu32, pReg.wrapping_add(0x10));
    }
    {
        pReg = m.r_u32(0x4ecd3cu32);
        m.w_u32(pReg /* REG::m0 */, 0x80000000u32);
        m.w_u32(pReg.wrapping_add(4 /* REG::m4 */), 0x4100047u32);
        m.w_u64(pReg.wrapping_add(8 /* REG::m8 */), 0x50000u64);
        {
            let __t7: u32 = 0x4f0800u32;
            let __t8: u32 = pReg;
            let __t9: u32 = 6u32;
            {
                let _ = m.call(0x1378e0, &[rt::sx(__t7), rt::sx(__t8), rt::sx(__t9)], &[]);
            }
        };
        m.w_u32(0x4ecd3cu32, pReg.wrapping_add(0x10));
    }
    {
        let __t10: u32 = this;
        {
            let _ = m.call(0x205440, &[rt::sx(__t10)], &[]);
        }
    };
    {
        let __t11: u32 = this.wrapping_add(off!(classCOCKPIT, mGauge));
        let __t12: i32 = (m.r_u16(this.wrapping_add(off!(classCOCKPIT, mGauge_timer))) as i32);
        let __t13: Ps2F32 = m.r_f32(this.wrapping_add(off!(classCOCKPIT, mEntry_alpha_rate)));
        entry_20c230__gauge_entry(m, __t11, __t12, __t13)
    };
    i = 1u8;
    'l0: loop {
        m.step();
        if !((i as i32) < 4i32) {
            break;
        }
        if (m.r_u8(
            ((this.wrapping_add(off!(classCOCKPIT, mGauge)))
                .wrapping_add((i as u32).wrapping_mul(0x88)))
            .wrapping_add(off!(classGAUGE, mBe_flag)),
        ) != 0)
        {
            {
                let __t14: u32 = (this.wrapping_add(off!(classCOCKPIT, mGauge)))
                    .wrapping_add((i as u32).wrapping_mul(0x88));
                let __t15: i32 = (i as i32).wrapping_sub(1i32);
                let __t16: Ps2F32 =
                    m.r_f32(this.wrapping_add(off!(classCOCKPIT, mEntry_alpha_rate)));
                entry_20c230__gauge_entry(m, __t14, __t15, __t16)
            };
        }
        i = ((i as i32).wrapping_add(1i32) as u8);
    }
    if (((m.r_u8(pPl.wrapping_add(2 /* classOBJ::mId */)) as i32) == 3i32)
        || ((m.r_u8(pPl.wrapping_add(2 /* classOBJ::mId */)) as i32) == 10i32))
    {
        {
            let __t17: u32 = this;
            {
                let _ = m.call(0x20cda0, &[rt::sx(__t17)], &[]);
            }
        };
    }
    if (!((m.r_u32(0x4ea19cu32) & 0x20000000u32) != 0)
        && ({
            let __t18: u32 = 0x4fe920u32;
            let __t19: u16 = m.r_u16(0x4be2e8u32);
            let __t20: u8 = 255u8;
            (m.call(0x1fc410, &[rt::sx(__t18), __t19 as u64, __t20 as u64], &[])
                .0 as i32)
        } >= 0i32))
    {
        let _ = {
            let __t21: u32 = 0x4ff610u32;
            (m.call(0x207490, &[rt::sx(__t21)], &[]).0 as i32)
        };
    }
    m.w_f32(0x4b1c3cu32, Ps2F32::from_bits(0x3f800000) /* 1.0 */);
    if ((m.r_u8(this.wrapping_add(off!(classCOCKPIT, mItem_num))) as i32) > 0i32) {
        i = 0u8;
        'l0: loop {
            m.step();
            if !((i as i32) < (m.r_u8(this.wrapping_add(off!(classCOCKPIT, mItem_num))) as i32)) {
                break;
            }
            if ((m.r_u32(0x4ea16cu32) & 0x40000u32) != 0) {
                if ((i as i32) == (m.r_i8(this.wrapping_add(off!(classCOCKPIT, mItem_cnt))) as i32))
                {
                    disp_flg = 1u8;
                } else {
                    disp_flg = 0u8;
                }
            } else {
                disp_flg = 0u8;
            }
            's1: {
                match (m.r_u32(
                    ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                        .wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(off!(ROUND_WORK, Type)),
                ) & 0xffffu32)
                {
                    8u32 => {
                        if (!((m.r_u32(0x4ea170u32) & 0x8000u32) != 0)
                            && ((m.r_u32(0x4ea16cu32) & 64u32) != 0))
                        {
                            's2: {
                                match (m.r_i32(
                                    ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                        .wrapping_add((i as u32).wrapping_mul(0x10)))
                                    .wrapping_add(off!(ROUND_WORK, Id_Type)),
                                ))
                                .wrapping_shr(8u32)
                                {
                                    0i32 | 3i32 | 4i32 => {
                                        let _ = {
                                            let __t22: u32 = 0x4f0830u32;
                                            let __t23: u16 = 0x29fu16;
                                            let __t24: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                                3i32
                                            } else {
                                                0i32
                                            })
                                                as u8);
                                            let __t25: i16 = 92i16;
                                            let __t26: i16 = (200i32
                                                .wrapping_add((i as i32).wrapping_mul(20i32))
                                                as i16);
                                            let __t27: u32 =
                                                (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                                                    153i32
                                                } else {
                                                    136i32
                                                }) | 0x3000i32)
                                                    as u32);
                                            let __t28: u32 = 0xfffffcu32;
                                            let __t29: u8 = 96u8;
                                            (m.call(
                                                0x2183d0,
                                                &[
                                                    rt::sx(__t22),
                                                    __t23 as u64,
                                                    __t24 as u64,
                                                    __t25 as i64 as u64,
                                                    __t26 as i64 as u64,
                                                    rt::sx(__t27),
                                                    rt::sx(__t28),
                                                    __t29 as u64,
                                                ],
                                                &[],
                                            )
                                            .0 as i16)
                                        };
                                        let _ = {
                                            let __t30: u32 = 0x4f0830u32;
                                            let __t31: u16 = ((m.r_i32(
                                                ((this.wrapping_add(off!(
                                                    classCOCKPIT,
                                                    mRound_item
                                                )))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                                .wrapping_add(off!(ROUND_WORK, Id_Type)),
                                            ) & 255i32)
                                                as u16);
                                            let __t32: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                                3i32
                                            } else {
                                                0i32
                                            })
                                                as u8);
                                            let __t33: i16 = 92i16;
                                            let __t34: i16 = (200i32
                                                .wrapping_add((i as i32).wrapping_mul(20i32))
                                                as i16);
                                            let __t35: u32 =
                                                (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                                                    153i32
                                                } else {
                                                    136i32
                                                }) | 0x3000i32)
                                                    as u32);
                                            let __t36: u32 = 0xfffffcu32;
                                            let __t37: u8 = 96u8;
                                            (m.call(
                                                0x2183d0,
                                                &[
                                                    rt::sx(__t30),
                                                    __t31 as u64,
                                                    __t32 as u64,
                                                    __t33 as i64 as u64,
                                                    __t34 as i64 as u64,
                                                    rt::sx(__t35),
                                                    rt::sx(__t36),
                                                    __t37 as u64,
                                                ],
                                                &[],
                                            )
                                            .0 as i16)
                                        };
                                        let _ = {
                                            let __t38: u32 = 0x4f0830u32;
                                            let __t39: u16 = 0x2a2u16;
                                            let __t40: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                                3i32
                                            } else {
                                                0i32
                                            })
                                                as u8);
                                            let __t41: i16 = 0i16;
                                            let __t42: i16 = 0i16;
                                            let __t43: u32 =
                                                (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                                                    153i32
                                                } else {
                                                    136i32
                                                }) | 0x2000i32)
                                                    as u32);
                                            let __t44: u32 = 0xfffffcu32;
                                            let __t45: u8 = 96u8;
                                            (m.call(
                                                0x2183d0,
                                                &[
                                                    rt::sx(__t38),
                                                    __t39 as u64,
                                                    __t40 as u64,
                                                    __t41 as i64 as u64,
                                                    __t42 as i64 as u64,
                                                    rt::sx(__t43),
                                                    rt::sx(__t44),
                                                    __t45 as u64,
                                                ],
                                                &[],
                                            )
                                            .0 as i16)
                                        };
                                    }
                                    1i32 => {
                                        let _ = {
                                            let __t46: u32 = 0x4f0830u32;
                                            let __t47: u16 = 0x2a0u16;
                                            let __t48: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                                3i32
                                            } else {
                                                0i32
                                            })
                                                as u8);
                                            let __t49: i16 = 92i16;
                                            let __t50: i16 = (200i32
                                                .wrapping_add((i as i32).wrapping_mul(20i32))
                                                as i16);
                                            let __t51: u32 =
                                                (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                                                    153i32
                                                } else {
                                                    136i32
                                                }) | 0x2000i32)
                                                    as u32);
                                            let __t52: u32 = 0xfffffcu32;
                                            let __t53: u8 = 96u8;
                                            (m.call(
                                                0x2183d0,
                                                &[
                                                    rt::sx(__t46),
                                                    __t47 as u64,
                                                    __t48 as u64,
                                                    __t49 as i64 as u64,
                                                    __t50 as i64 as u64,
                                                    rt::sx(__t51),
                                                    rt::sx(__t52),
                                                    __t53 as u64,
                                                ],
                                                &[],
                                            )
                                            .0 as i16)
                                        };
                                    }
                                    2i32 => {
                                        let _ = {
                                            let __t54: u32 = 0x4f0830u32;
                                            let __t55: u16 = 0x2a1u16;
                                            let __t56: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                                3i32
                                            } else {
                                                0i32
                                            })
                                                as u8);
                                            let __t57: i16 = 92i16;
                                            let __t58: i16 = (200i32
                                                .wrapping_add((i as i32).wrapping_mul(20i32))
                                                as i16);
                                            let __t59: u32 =
                                                (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                                                    153i32
                                                } else {
                                                    136i32
                                                }) | 0x2000i32)
                                                    as u32);
                                            let __t60: u32 = 0xfffffcu32;
                                            let __t61: u8 = 96u8;
                                            (m.call(
                                                0x2183d0,
                                                &[
                                                    rt::sx(__t54),
                                                    __t55 as u64,
                                                    __t56 as u64,
                                                    __t57 as i64 as u64,
                                                    __t58 as i64 as u64,
                                                    rt::sx(__t59),
                                                    rt::sx(__t60),
                                                    __t61 as u64,
                                                ],
                                                &[],
                                            )
                                            .0 as i16)
                                        };
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    1u32 => {
                        pChr = m.r_u32(
                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                            .wrapping_add(off!(ROUND_WORK, Addr)),
                        );
                        if ((m.r_u32(
                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                            .wrapping_add(off!(ROUND_WORK, Type)),
                        ) & 0x80000000u32)
                            != 0)
                        {
                            disp_flg = (((disp_flg as i32) | 128i32) as u8);
                        }
                        {
                            let __t62: u32 = this;
                            let __t63: i32 = (i as i32);
                            let __t64: u32 = ({
                                let __a = 0x436170u32.wrapping_add(
                                    (m.r_u8(pChr.wrapping_add(2 /* classOBJ::mId */)) as u32),
                                );
                                m.r_u8(__a)
                            } as u32);
                            let __t65: i32 = (if (({
                                let __a = 0x434570u32.wrapping_add(
                                    (m.r_u8(pChr.wrapping_add(2 /* classOBJ::mId */)) as u32)
                                        .wrapping_mul(8),
                                );
                                m.r_u64(__a)
                            } & 3u64)
                                != 0)
                            {
                                rt::div_s32(
                                    (m.r_i16(pChr.wrapping_add(0x382 /* classOBJ::mLife */))
                                        as i32)
                                        .wrapping_mul(40i32),
                                    (m.r_i16(pChr.wrapping_add(0x380 /* classOBJ::mLife_max */))
                                        as i32),
                                )
                            } else {
                                (-1i32)
                            });
                            let __t66: u8 = disp_flg;
                            {
                                let _ = m.call(
                                    0x209430,
                                    &[
                                        rt::sx(__t62),
                                        __t63 as i64 as u64,
                                        rt::sx(__t64),
                                        __t65 as i64 as u64,
                                        __t66 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    2u32 => {
                        pWeapon = m.r_u32(
                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                            .wrapping_add(off!(ROUND_WORK, Addr)),
                        );
                        {
                            let __t67: u32 = this;
                            let __t68: i32 = (i as i32);
                            let __t69: u32 = (m
                                .r_u8(pWeapon.wrapping_add(0x696 /* classOBJ::mIcon_id */))
                                as u32);
                            let __t70: i32 = (-1i32);
                            let __t71: u8 = disp_flg;
                            {
                                let _ = m.call(
                                    0x209430,
                                    &[
                                        rt::sx(__t67),
                                        __t68 as i64 as u64,
                                        rt::sx(__t69),
                                        __t70 as i64 as u64,
                                        __t71 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    3u32 => {
                        's2: {
                            match (m.r_i32(
                                ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                    .wrapping_add((i as u32).wrapping_mul(0x10)))
                                .wrapping_add(off!(ROUND_WORK, Id_Type)),
                            ))
                            .wrapping_shr(8u32)
                            {
                                0i32 | 4i32 | 6i32 | 7i32 | 10i32 => {}
                                1i32 => {
                                    if ((m.r_u32(
                                        ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                            .wrapping_add((i as u32).wrapping_mul(0x10)))
                                        .wrapping_add(off!(ROUND_WORK, Type)),
                                    ) & 0x80000000u32)
                                        != 0)
                                    {
                                        disp_flg = (((disp_flg as i32) | 128i32) as u8);
                                    }
                                    's3: {
                                        match (m.r_i32(
                                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                            .wrapping_add(off!(ROUND_WORK, Id_Type)),
                                        ) & 255i32)
                                        {
                                            4i32 | 5i32 => {
                                                item_id = 0x100u32;
                                            }
                                            _ => {
                                                item_id = ({
                                                    let __a =
                                                        (m.r_u32(
                                                            ((this.wrapping_add(off!(
                                                                classCOCKPIT,
                                                                mRound_item
                                                            )))
                                                            .wrapping_add(
                                                                (i as u32).wrapping_mul(0x10),
                                                            ))
                                                            .wrapping_add(off!(ROUND_WORK, Addr)),
                                                        ))
                                                        .wrapping_add(
                                                            0x64, /* classOBJ::mItem_id */
                                                        );
                                                    m.r_u16(__a)
                                                }
                                                    as u32);
                                            }
                                        }
                                    }
                                    if !(item_id != 0) {
                                        {
                                            let __t72: u32 = this;
                                            let __t73: i32 = (i as i32);
                                            let __t74: u32 = 0x101u32;
                                            let __t75: i32 = (-1i32);
                                            let __t76: u8 = disp_flg;
                                            {
                                                let _ = m.call(
                                                    0x209430,
                                                    &[
                                                        rt::sx(__t72),
                                                        __t73 as i64 as u64,
                                                        rt::sx(__t74),
                                                        __t75 as i64 as u64,
                                                        __t76 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    } else {
                                        if ((item_id >= 0x100u32) && (item_id < 0x107u32)) {
                                            {
                                                let __t77: u32 = this;
                                                let __t78: i32 = (i as i32);
                                                let __t79: u32 = item_id;
                                                let __t80: i32 = (-1i32);
                                                let __t81: u8 = disp_flg;
                                                {
                                                    let _ = m.call(
                                                        0x209430,
                                                        &[
                                                            rt::sx(__t77),
                                                            __t78 as i64 as u64,
                                                            rt::sx(__t79),
                                                            __t80 as i64 as u64,
                                                            __t81 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        }
                                    }
                                }
                                2i32 => {
                                    item_id = ({
                                        let __a = (m.r_u32(
                                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                            .wrapping_add(off!(ROUND_WORK, Addr)),
                                        ))
                                        .wrapping_add(0x64 /* classOBJ::mItem_id */);
                                        m.r_u16(__a)
                                    } as u32);
                                    if !(item_id != 0) {
                                        's3: {
                                            match (m.r_i32(
                                                ((this.wrapping_add(off!(
                                                    classCOCKPIT,
                                                    mRound_item
                                                )))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                                .wrapping_add(off!(ROUND_WORK, Id_Type)),
                                            ) & 15i32)
                                            {
                                                0i32 | 1i32 => {
                                                    icon_id = 0x100u32;
                                                }
                                                _ => {
                                                    icon_id = 0x100u32;
                                                }
                                            }
                                        }
                                        {
                                            let __t82: u32 = this;
                                            let __t83: i32 = (i as i32);
                                            let __t84: u32 = icon_id;
                                            let __t85: i32 = (-1i32);
                                            let __t86: u8 = disp_flg;
                                            {
                                                let _ = m.call(
                                                    0x209430,
                                                    &[
                                                        rt::sx(__t82),
                                                        __t83 as i64 as u64,
                                                        rt::sx(__t84),
                                                        __t85 as i64 as u64,
                                                        __t86 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    } else {
                                        if ((item_id >= 0x100u32) && (item_id < 0x107u32)) {
                                            {
                                                let __t87: u32 = this;
                                                let __t88: i32 = (i as i32);
                                                let __t89: u32 = item_id;
                                                let __t90: i32 = (-1i32);
                                                let __t91: u8 = disp_flg;
                                                {
                                                    let _ = m.call(
                                                        0x209430,
                                                        &[
                                                            rt::sx(__t87),
                                                            __t88 as i64 as u64,
                                                            rt::sx(__t89),
                                                            __t90 as i64 as u64,
                                                            __t91 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        }
                                    }
                                }
                                3i32 => {
                                    item_id = ({
                                        let __a = (m.r_u32(
                                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                            .wrapping_add(off!(ROUND_WORK, Addr)),
                                        ))
                                        .wrapping_add(0x64 /* classOBJ::mItem_id */);
                                        m.r_u16(__a)
                                    } as u32);
                                    if !(item_id != 0) {
                                        {
                                            let __t92: u32 = this;
                                            let __t93: i32 = (i as i32);
                                            let __t94: u32 = 0x103u32;
                                            let __t95: i32 = (-1i32);
                                            let __t96: u8 = disp_flg;
                                            {
                                                let _ = m.call(
                                                    0x209430,
                                                    &[
                                                        rt::sx(__t92),
                                                        __t93 as i64 as u64,
                                                        rt::sx(__t94),
                                                        __t95 as i64 as u64,
                                                        __t96 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    } else {
                                        if ((item_id >= 0x100u32) && (item_id < 0x107u32)) {
                                            {
                                                let __t97: u32 = this;
                                                let __t98: i32 = (i as i32);
                                                let __t99: u32 = item_id;
                                                let __t100: i32 = (-1i32);
                                                let __t101: u8 = disp_flg;
                                                {
                                                    let _ = m.call(
                                                        0x209430,
                                                        &[
                                                            rt::sx(__t97),
                                                            __t98 as i64 as u64,
                                                            rt::sx(__t99),
                                                            __t100 as i64 as u64,
                                                            __t101 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        }
                                    }
                                }
                                5i32 => {
                                    if ((m.r_u32(
                                        ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                            .wrapping_add((i as u32).wrapping_mul(0x10)))
                                        .wrapping_add(off!(ROUND_WORK, Type)),
                                    ) & 0x80000000u32)
                                        != 0)
                                    {
                                        disp_flg = (((disp_flg as i32) | 128i32) as u8);
                                    }
                                    item_id = ({
                                        let __a = (m.r_u32(
                                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                            .wrapping_add(off!(ROUND_WORK, Addr)),
                                        ))
                                        .wrapping_add(0x64 /* classOBJ::mItem_id */);
                                        m.r_u16(__a)
                                    } as u32);
                                    if !(item_id != 0) {
                                        {
                                            let __t102: u32 = this;
                                            let __t103: i32 = (i as i32);
                                            let __t104: u32 = 0x101u32;
                                            let __t105: i32 = (-1i32);
                                            let __t106: u8 = disp_flg;
                                            {
                                                let _ = m.call(
                                                    0x209430,
                                                    &[
                                                        rt::sx(__t102),
                                                        __t103 as i64 as u64,
                                                        rt::sx(__t104),
                                                        __t105 as i64 as u64,
                                                        __t106 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    } else {
                                        if ((item_id >= 0x100u32) && (item_id < 0x107u32)) {
                                            {
                                                let __t107: u32 = this;
                                                let __t108: i32 = (i as i32);
                                                let __t109: u32 = item_id;
                                                let __t110: i32 = (-1i32);
                                                let __t111: u8 = disp_flg;
                                                {
                                                    let _ = m.call(
                                                        0x209430,
                                                        &[
                                                            rt::sx(__t107),
                                                            __t108 as i64 as u64,
                                                            rt::sx(__t109),
                                                            __t110 as i64 as u64,
                                                            __t111 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        }
                                    }
                                }
                                8i32 => {
                                    {
                                        item_id = ({
                                            let __a = (m.r_u32(
                                                ((this.wrapping_add(off!(
                                                    classCOCKPIT,
                                                    mRound_item
                                                )))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                                .wrapping_add(off!(ROUND_WORK, Addr)),
                                            ))
                                            .wrapping_add(0x64 /* classOBJ::mItem_id */);
                                            m.r_u16(__a)
                                        }
                                            as u32);
                                        pObj = {
                                            let __a = ({
                                                let __a = ((0x4ff610u32.wrapping_add(off!(
                                                    classCOCKPIT,
                                                    mRound_item
                                                )))
                                                .wrapping_add(
                                                    (m.r_i8(0x4ff610u32.wrapping_add(off!(
                                                        classCOCKPIT,
                                                        mItem_cnt
                                                    )))
                                                        as u32)
                                                        .wrapping_mul(0x10),
                                                ))
                                                .wrapping_add(off!(ROUND_WORK, Addr));
                                                m.r_u32(__a)
                                            })
                                            .wrapping_add(0x10 /* classOBJ::mp10 */);
                                            m.r_u32(__a)
                                        };
                                        if !(item_id != 0) {
                                            if (((m.r_u8(pPl.wrapping_add(2 /* classOBJ::mId */))
                                                as i32)
                                                & 240i32)
                                                == 16i32)
                                            {
                                                if (!(((m.r_u8(
                                                    pObj.wrapping_add(
                                                        0x1a, /* classOBJ::m1a */
                                                    ),
                                                )
                                                    as i32)
                                                    & 128i32)
                                                    != 0)
                                                    && ((m.r_u64(pPl.wrapping_add(
                                                        0x20, /* classOBJ::mCondition */
                                                    )) & 128u64)
                                                        != 0))
                                                {
                                                    {
                                                        let __t112: u32 = this;
                                                        let __t113: i32 = (i as i32);
                                                        let __t114: u32 = 0x106u32;
                                                        let __t115: i32 = (-1i32);
                                                        let __t116: u8 = disp_flg;
                                                        {
                                                            let _ = m.call(
                                                                0x209430,
                                                                &[
                                                                    rt::sx(__t112),
                                                                    __t113 as i64 as u64,
                                                                    rt::sx(__t114),
                                                                    __t115 as i64 as u64,
                                                                    __t116 as u64,
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                } else {
                                                    {
                                                        let __t117: u32 = this;
                                                        let __t118: i32 = (i as i32);
                                                        let __t119: u32 = 0x103u32;
                                                        let __t120: i32 = (-1i32);
                                                        let __t121: u8 = disp_flg;
                                                        {
                                                            let _ = m.call(
                                                                0x209430,
                                                                &[
                                                                    rt::sx(__t117),
                                                                    __t118 as i64 as u64,
                                                                    rt::sx(__t119),
                                                                    __t120 as i64 as u64,
                                                                    __t121 as u64,
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                }
                                            } else {
                                                {
                                                    let __t122: u32 = this;
                                                    let __t123: i32 = (i as i32);
                                                    let __t124: u32 = 0x103u32;
                                                    let __t125: i32 = (-1i32);
                                                    let __t126: u8 = disp_flg;
                                                    {
                                                        let _ = m.call(
                                                            0x209430,
                                                            &[
                                                                rt::sx(__t122),
                                                                __t123 as i64 as u64,
                                                                rt::sx(__t124),
                                                                __t125 as i64 as u64,
                                                                __t126 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                            }
                                        } else {
                                            if ((item_id >= 0x100u32) && (item_id < 0x107u32)) {
                                                {
                                                    let __t127: u32 = this;
                                                    let __t128: i32 = (i as i32);
                                                    let __t129: u32 = item_id;
                                                    let __t130: i32 = (-1i32);
                                                    let __t131: u8 = disp_flg;
                                                    {
                                                        let _ = m.call(
                                                            0x209430,
                                                            &[
                                                                rt::sx(__t127),
                                                                __t128 as i64 as u64,
                                                                rt::sx(__t129),
                                                                __t130 as i64 as u64,
                                                                __t131 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                            }
                                        }
                                    }
                                }
                                9i32 => {
                                    item_id = ({
                                        let __a = (m.r_u32(
                                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                            .wrapping_add(off!(ROUND_WORK, Addr)),
                                        ))
                                        .wrapping_add(0x64 /* classOBJ::mItem_id */);
                                        m.r_u16(__a)
                                    } as u32);
                                    if !(item_id != 0) {
                                        {
                                            let __t132: u32 = this;
                                            let __t133: i32 = (i as i32);
                                            let __t134: u32 = 0x101u32;
                                            let __t135: i32 = (-1i32);
                                            let __t136: u8 = disp_flg;
                                            {
                                                let _ = m.call(
                                                    0x209430,
                                                    &[
                                                        rt::sx(__t132),
                                                        __t133 as i64 as u64,
                                                        rt::sx(__t134),
                                                        __t135 as i64 as u64,
                                                        __t136 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    } else {
                                        if ((item_id >= 0x100u32) && (item_id < 0x107u32)) {
                                            {
                                                let __t137: u32 = this;
                                                let __t138: i32 = (i as i32);
                                                let __t139: u32 = item_id;
                                                let __t140: i32 = (-1i32);
                                                let __t141: u8 = disp_flg;
                                                {
                                                    let _ = m.call(
                                                        0x209430,
                                                        &[
                                                            rt::sx(__t137),
                                                            __t138 as i64 as u64,
                                                            rt::sx(__t139),
                                                            __t140 as i64 as u64,
                                                            __t141 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        }
                                    }
                                }
                                11i32 => {
                                    if ((m.r_u32(
                                        ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                            .wrapping_add((i as u32).wrapping_mul(0x10)))
                                        .wrapping_add(off!(ROUND_WORK, Type)),
                                    ) & 0x80000000u32)
                                        != 0)
                                    {
                                        disp_flg = (((disp_flg as i32) | 128i32) as u8);
                                    }
                                    item_id = ({
                                        let __a = (m.r_u32(
                                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                                            .wrapping_add(off!(ROUND_WORK, Addr)),
                                        ))
                                        .wrapping_add(0x64 /* classOBJ::mItem_id */);
                                        m.r_u16(__a)
                                    } as u32);
                                    if !(item_id != 0) {
                                        {
                                            let __t142: u32 = this;
                                            let __t143: i32 = (i as i32);
                                            let __t144: u32 = 0x101u32;
                                            let __t145: i32 = (-1i32);
                                            let __t146: u8 = disp_flg;
                                            {
                                                let _ = m.call(
                                                    0x209430,
                                                    &[
                                                        rt::sx(__t142),
                                                        __t143 as i64 as u64,
                                                        rt::sx(__t144),
                                                        __t145 as i64 as u64,
                                                        __t146 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    } else {
                                        if ((item_id >= 0x100u32) && (item_id < 0x107u32)) {
                                            {
                                                let __t147: u32 = this;
                                                let __t148: i32 = (i as i32);
                                                let __t149: u32 = item_id;
                                                let __t150: i32 = (-1i32);
                                                let __t151: u8 = disp_flg;
                                                {
                                                    let _ = m.call(
                                                        0x209430,
                                                        &[
                                                            rt::sx(__t147),
                                                            __t148 as i64 as u64,
                                                            rt::sx(__t149),
                                                            __t150 as i64 as u64,
                                                            __t151 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    6u32 => {
                        if ((m.r_u32(
                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                            .wrapping_add(off!(ROUND_WORK, Type)),
                        ) & 0x80000000u32)
                            != 0)
                        {
                            disp_flg = (((disp_flg as i32) | 128i32) as u8);
                        }
                        {
                            let __t152: u32 = this;
                            let __t153: i32 = (i as i32);
                            let __t154: u32 = 0x102u32;
                            let __t155: i32 = (-1i32);
                            let __t156: u8 = disp_flg;
                            {
                                let _ = m.call(
                                    0x209430,
                                    &[
                                        rt::sx(__t152),
                                        __t153 as i64 as u64,
                                        rt::sx(__t154),
                                        __t155 as i64 as u64,
                                        __t156 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    4u32 => {
                        {
                            let __t157: u32 = this;
                            let __t158: i32 = (i as i32);
                            let __t159: u32 = 0x104u32;
                            let __t160: i32 = (-1i32);
                            let __t161: u8 = disp_flg;
                            {
                                let _ = m.call(
                                    0x209430,
                                    &[
                                        rt::sx(__t157),
                                        __t158 as i64 as u64,
                                        rt::sx(__t159),
                                        __t160 as i64 as u64,
                                        __t161 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    5u32 => {
                        if ((m.r_u32(
                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                            .wrapping_add(off!(ROUND_WORK, Type)),
                        ) & 0x80000000u32)
                            != 0)
                        {
                            disp_flg = (((disp_flg as i32) | 128i32) as u8);
                        }
                        {
                            let __t162: u32 = this;
                            let __t163: i32 = (i as i32);
                            let __t164: u32 = ((m.r_i32(
                                ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                    .wrapping_add((i as u32).wrapping_mul(0x10)))
                                .wrapping_add(off!(ROUND_WORK, Id_Type)),
                            ) & 255i32) as u32);
                            let __t165: i32 = (-1i32);
                            let __t166: u8 = disp_flg;
                            {
                                let _ = m.call(
                                    0x209430,
                                    &[
                                        rt::sx(__t162),
                                        __t163 as i64 as u64,
                                        rt::sx(__t164),
                                        __t165 as i64 as u64,
                                        __t166 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    7u32 => {
                        if ((m.r_u32(
                            ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                .wrapping_add((i as u32).wrapping_mul(0x10)))
                            .wrapping_add(off!(ROUND_WORK, Type)),
                        ) & 0x80000000u32)
                            != 0)
                        {
                            disp_flg = (((disp_flg as i32) | 128i32) as u8);
                        }
                        {
                            let __t167: u32 = this;
                            let __t168: i32 = (i as i32);
                            let __t169: u32 = ((m.r_i32(
                                ((this.wrapping_add(off!(classCOCKPIT, mRound_item)))
                                    .wrapping_add((i as u32).wrapping_mul(0x10)))
                                .wrapping_add(off!(ROUND_WORK, Id_Type)),
                            ) & 255i32) as u32);
                            let __t170: i32 = (-1i32);
                            let __t171: u8 = disp_flg;
                            {
                                let _ = m.call(
                                    0x209430,
                                    &[
                                        rt::sx(__t167),
                                        __t168 as i64 as u64,
                                        rt::sx(__t169),
                                        __t170 as i64 as u64,
                                        __t171 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    0u32 => {}
                    _ => {
                        return;
                    }
                }
            }
            i = ((i as i32).wrapping_add(1i32) as u8);
        }
        if (!((m.r_u32(0x4ea170u32) & 0x8000u32) != 0)
            && (((m.r_u8(this.wrapping_add(off!(classCOCKPIT, mRno0))) as i32) == 3i32)
                || ((m.r_u8(this.wrapping_add(off!(classCOCKPIT, mRno0))) as i32) == 4i32)))
        {
            {
                let _ = m.call(0x201be0, &[], &[]);
            };
        }
    }
    if (m.r_u8(this.wrapping_add(off!(classCOCKPIT, mL1_flg))) != 0) {
        {
            let __t172: u32 = this;
            let __t173: i32 = (-1i32);
            let __t174: u32 = 0xffffu32;
            let __t175: i32 = 0i32;
            let __t176: u8 = 1u8;
            {
                let _ = m.call(
                    0x209430,
                    &[
                        rt::sx(__t172),
                        __t173 as i64 as u64,
                        rt::sx(__t174),
                        __t175 as i64 as u64,
                        __t176 as u64,
                    ],
                    &[],
                );
            }
        };
        m.w_u8(this.wrapping_add(off!(classCOCKPIT, mL1_flg)), 0u8);
    }
    let _ = (m.call(0x204680, &[], &[]).0 as u8);
    if ((m.r_u16(0x4be2e8u32) as i32) == 137i32) {
        let _ = (m.call(0x2042f0, &[], &[]).0 as u8);
    }
    {
        pReg = m.r_u32(0x4ecd3cu32);
        m.w_u32(pReg /* REG::m0 */, 0x80000000u32);
        m.w_u32(pReg.wrapping_add(4 /* REG::m4 */), 0x4100047u32);
        m.w_u64(pReg.wrapping_add(8 /* REG::m8 */), 0x517fdu64);
        {
            let __t177: u32 = 0x4f0800u32;
            let __t178: u32 = pReg;
            let __t179: u32 = 6u32;
            {
                let _ = m.call(
                    0x1378e0,
                    &[rt::sx(__t177), rt::sx(__t178), rt::sx(__t179)],
                    &[],
                );
            }
        };
        m.w_u32(0x4ecd3cu32, pReg.wrapping_add(0x10));
    }
    {
        pReg = m.r_u32(0x4ecd3cu32);
        m.w_u32(pReg /* REG::m0 */, 0x80000000u32);
        m.w_u32(pReg.wrapping_add(4 /* REG::m4 */), 0x4100047u32);
        m.w_u64(pReg.wrapping_add(8 /* REG::m8 */), 0x5000fu64);
        {
            let __t180: u32 = 0x4f0800u32;
            let __t181: u32 = pReg;
            let __t182: u32 = 6u32;
            {
                let _ = m.call(
                    0x1378e0,
                    &[rt::sx(__t180), rt::sx(__t181), rt::sx(__t182)],
                    &[],
                );
            }
        };
        m.w_u32(0x4ecd3cu32, pReg.wrapping_add(0x10));
    }
}

fn entry_20c230__gauge_entry(m: &mut Mem<'_>, mut pGauge: u32, mut no: i32, mut alpha: Ps2F32) {
    's0: {
        match ({
            let __a = (m.r_u32(pGauge.wrapping_add(off!(classGAUGE, mpParam))))
                .wrapping_add(1 /* GAUGE_PARAM::mType */);
            m.r_u8(__a)
        } as i32)
        {
            0i32 => {
                {
                    let __t1: u32 = pGauge;
                    let __t2: i32 = no;
                    let __t3: Ps2F32 = alpha;
                    {
                        let _ = m.call(0x20f400, &[rt::sx(__t1), __t2 as i64 as u64], &[__t3]);
                    }
                };
            }
            1i32 => {
                {
                    let __t4: u32 = pGauge;
                    let __t5: i32 = no;
                    let __t6: Ps2F32 = alpha;
                    {
                        let _ = m.call(0x20eed0, &[rt::sx(__t4), __t5 as i64 as u64], &[__t6]);
                    }
                };
            }
            2i32 => {
                {
                    let __t7: u32 = pGauge;
                    let __t8: i32 = no;
                    let __t9: Ps2F32 = alpha;
                    {
                        let _ = m.call(0x20e3f0, &[rt::sx(__t7), __t8 as i64 as u64], &[__t9]);
                    }
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_20c230(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        entry_20c230_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::ROUND_WORK, Addr) == 0x8);
    assert!(core::mem::offset_of!(sor_types::ROUND_WORK, Id_Type) == 0x4);
    assert!(core::mem::offset_of!(sor_types::ROUND_WORK, Type) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mEntry_alpha_rate) == 0x4410);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mGauge) == 0x2bc);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mGauge_timer) == 0x440c);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mItem_cnt) == 0x269);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mItem_num) == 0x268);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mL1_flg) == 0x4dc);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mRno0) == 0x43ac);
    assert!(core::mem::offset_of!(sor_types::classCOCKPIT, mRound_item) == 0x26c);
    assert!(core::mem::offset_of!(sor_types::classGAUGE, mBe_flag) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classGAUGE, mpParam) == 0x0);
};
