//! Draft translations of `c_sndsys` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `sevol_clear` at `0x229d00` (80 bytes), from `c_sndsys/229d00_sevol_clear.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn sevol_clear_229d00(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    sevol_clear_229d00_body(&mut m)
}

fn sevol_clear_229d00_body(m: &mut Mem<'_>) {
    m.w_u8(0x507e31u32, 0u8);
    let _ = {
        let __t1: i32 = 0xfe0000i32;
        let __t2: i32 = 0i32;
        (m.call(0x1484c0, &[__t1 as i64 as u64, __t2 as i64 as u64], &[])
            .0 as i32)
    };
    {
        let __a = 0x507e2fu32;
        let __v = m.r_u8(0x507e2cu32);
        m.w_u8(__a, __v);
    }
    {
        let __t3: u32 = 0x504cc0u32;
        let __t4: i32 = 0i32;
        let __t5: i32 = (-1i32);
        let __t6: i32 = (-1i32);
        {
            let _ = m.call(
                0x229890,
                &[
                    rt::sx(__t3),
                    __t4 as i64 as u64,
                    __t5 as i64 as u64,
                    __t6 as i64 as u64,
                ],
                &[],
            );
        }
    };
    return;
}

pub(super) fn run_229d00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        sevol_clear_229d00_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

/// `secall_clear` at `0x229d50` (1816 bytes), from `c_sndsys/229d50_secall_clear.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn secall_clear_229d50(g: &mut dyn Guest, type_: u8) {
    let mut m = Mem::new(g);
    secall_clear_229d50_body(&mut m, type_)
}

fn secall_clear_229d50_body(m: &mut Mem<'_>, mut type_: u8) {
    let mut core0_bit: u32 = 0u32;
    let mut core1_bit: u32 = 0u32;
    let mut tmp: u32 = 0u32;
    's0: {
        match (type_ as i32) {
            0i32 => {
                core0_bit = 0xffffffu32;
                core1_bit = 0xffffffu32;
                tmp = {
                    let __t1: u8 = 0u8;
                    let __t2: u32 = 0x4000400u32;
                    (m.call(0x22a470, &[__t1 as u64, rt::sx(__t2)], &[]).0 as u32)
                };
                core0_bit = (core0_bit & !tmp);
                tmp = {
                    let __t3: u8 = 1u8;
                    let __t4: u32 = 0x4000400u32;
                    (m.call(0x22a470, &[__t3 as u64, rt::sx(__t4)], &[]).0 as u32)
                };
                core1_bit = (core1_bit & !tmp);
            }
            1i32 => {
                core0_bit = 0xffffffu32;
                core1_bit = 0xffffffu32;
                tmp = {
                    let __t5: u8 = 0u8;
                    let __t6: u32 = 0x4000400u32;
                    (m.call(0x22a470, &[__t5 as u64, rt::sx(__t6)], &[]).0 as u32)
                };
                core0_bit = (core0_bit & !tmp);
                tmp = {
                    let __t7: u8 = 1u8;
                    let __t8: u32 = 0x4000400u32;
                    (m.call(0x22a470, &[__t7 as u64, rt::sx(__t8)], &[]).0 as u32)
                };
                core1_bit = (core1_bit & !tmp);
                tmp = {
                    let __t9: u8 = 0u8;
                    let __t10: u32 = 0x3170c00u32;
                    (m.call(0x22a470, &[__t9 as u64, rt::sx(__t10)], &[]).0 as u32)
                };
                core0_bit = (core0_bit & !tmp);
                tmp = {
                    let __t11: u8 = 1u8;
                    let __t12: u32 = 0x3170c00u32;
                    (m.call(0x22a470, &[__t11 as u64, rt::sx(__t12)], &[]).0 as u32)
                };
                core1_bit = (core1_bit & !tmp);
                tmp = {
                    let __t13: u8 = 0u8;
                    let __t14: u32 = 0x150c00u32;
                    (m.call(0x22a470, &[__t13 as u64, rt::sx(__t14)], &[]).0 as u32)
                };
                core0_bit = (core0_bit & !tmp);
                tmp = {
                    let __t15: u8 = 1u8;
                    let __t16: u32 = 0x150c00u32;
                    (m.call(0x22a470, &[__t15 as u64, rt::sx(__t16)], &[]).0 as u32)
                };
                core1_bit = (core1_bit & !tmp);
            }
            2i32 => {
                core0_bit = 0u32;
                core1_bit = 0u32;
                tmp = {
                    let __t17: u8 = 0u8;
                    let __t18: u32 = 0x8490b00u32;
                    (m.call(0x22a470, &[__t17 as u64, rt::sx(__t18)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t19: u8 = 1u8;
                    let __t20: u32 = 0x8490b00u32;
                    (m.call(0x22a470, &[__t19 as u64, rt::sx(__t20)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t21: u8 = 0u8;
                    let __t22: u32 = 0xb490b00u32;
                    (m.call(0x22a470, &[__t21 as u64, rt::sx(__t22)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t23: u8 = 1u8;
                    let __t24: u32 = 0xb490b00u32;
                    (m.call(0x22a470, &[__t23 as u64, rt::sx(__t24)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t25: u8 = 0u8;
                    let __t26: u32 = 0xe490b00u32;
                    (m.call(0x22a470, &[__t25 as u64, rt::sx(__t26)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t27: u8 = 1u8;
                    let __t28: u32 = 0xe490b00u32;
                    (m.call(0x22a470, &[__t27 as u64, rt::sx(__t28)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t29: u8 = 0u8;
                    let __t30: u32 = 0x11490b00u32;
                    (m.call(0x22a470, &[__t29 as u64, rt::sx(__t30)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t31: u8 = 1u8;
                    let __t32: u32 = 0x11490b00u32;
                    (m.call(0x22a470, &[__t31 as u64, rt::sx(__t32)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
            }
            3i32 => {
                core0_bit = 0u32;
                core1_bit = 0u32;
                tmp = {
                    let __t33: u8 = 0u8;
                    let __t34: u32 = 0x10020c00u32;
                    (m.call(0x22a470, &[__t33 as u64, rt::sx(__t34)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t35: u8 = 1u8;
                    let __t36: u32 = 0x10020c00u32;
                    (m.call(0x22a470, &[__t35 as u64, rt::sx(__t36)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t37: u8 = 0u8;
                    let __t38: u32 = 0x11020c00u32;
                    (m.call(0x22a470, &[__t37 as u64, rt::sx(__t38)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t39: u8 = 1u8;
                    let __t40: u32 = 0x11020c00u32;
                    (m.call(0x22a470, &[__t39 as u64, rt::sx(__t40)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t41: u8 = 0u8;
                    let __t42: u32 = 0x12020c00u32;
                    (m.call(0x22a470, &[__t41 as u64, rt::sx(__t42)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t43: u8 = 1u8;
                    let __t44: u32 = 0x12020c00u32;
                    (m.call(0x22a470, &[__t43 as u64, rt::sx(__t44)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t45: u8 = 0u8;
                    let __t46: u32 = 0x13020c00u32;
                    (m.call(0x22a470, &[__t45 as u64, rt::sx(__t46)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t47: u8 = 1u8;
                    let __t48: u32 = 0x13020c00u32;
                    (m.call(0x22a470, &[__t47 as u64, rt::sx(__t48)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t49: u8 = 0u8;
                    let __t50: u32 = 0x14020c00u32;
                    (m.call(0x22a470, &[__t49 as u64, rt::sx(__t50)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t51: u8 = 1u8;
                    let __t52: u32 = 0x14020c00u32;
                    (m.call(0x22a470, &[__t51 as u64, rt::sx(__t52)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t53: u8 = 0u8;
                    let __t54: u32 = 0x15020c00u32;
                    (m.call(0x22a470, &[__t53 as u64, rt::sx(__t54)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t55: u8 = 1u8;
                    let __t56: u32 = 0x15020c00u32;
                    (m.call(0x22a470, &[__t55 as u64, rt::sx(__t56)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t57: u8 = 0u8;
                    let __t58: u32 = 0x16020c00u32;
                    (m.call(0x22a470, &[__t57 as u64, rt::sx(__t58)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t59: u8 = 1u8;
                    let __t60: u32 = 0x16020c00u32;
                    (m.call(0x22a470, &[__t59 as u64, rt::sx(__t60)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t61: u8 = 0u8;
                    let __t62: u32 = 0x17020c00u32;
                    (m.call(0x22a470, &[__t61 as u64, rt::sx(__t62)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t63: u8 = 1u8;
                    let __t64: u32 = 0x17020c00u32;
                    (m.call(0x22a470, &[__t63 as u64, rt::sx(__t64)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
            }
            4i32 => {
                core0_bit = 0u32;
                core1_bit = 0u32;
                tmp = {
                    let __t65: u8 = 0u8;
                    let __t66: u32 = 0x20c00u32;
                    (m.call(0x22a470, &[__t65 as u64, rt::sx(__t66)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t67: u8 = 1u8;
                    let __t68: u32 = 0x20c00u32;
                    (m.call(0x22a470, &[__t67 as u64, rt::sx(__t68)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t69: u8 = 0u8;
                    let __t70: u32 = 0x1020c00u32;
                    (m.call(0x22a470, &[__t69 as u64, rt::sx(__t70)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t71: u8 = 1u8;
                    let __t72: u32 = 0x1020c00u32;
                    (m.call(0x22a470, &[__t71 as u64, rt::sx(__t72)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t73: u8 = 0u8;
                    let __t74: u32 = 0x2020c00u32;
                    (m.call(0x22a470, &[__t73 as u64, rt::sx(__t74)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t75: u8 = 1u8;
                    let __t76: u32 = 0x2020c00u32;
                    (m.call(0x22a470, &[__t75 as u64, rt::sx(__t76)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t77: u8 = 0u8;
                    let __t78: u32 = 0x3020c00u32;
                    (m.call(0x22a470, &[__t77 as u64, rt::sx(__t78)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t79: u8 = 1u8;
                    let __t80: u32 = 0x3020c00u32;
                    (m.call(0x22a470, &[__t79 as u64, rt::sx(__t80)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t81: u8 = 0u8;
                    let __t82: u32 = 0x4020c00u32;
                    (m.call(0x22a470, &[__t81 as u64, rt::sx(__t82)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t83: u8 = 1u8;
                    let __t84: u32 = 0x4020c00u32;
                    (m.call(0x22a470, &[__t83 as u64, rt::sx(__t84)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t85: u8 = 0u8;
                    let __t86: u32 = 0x5020c00u32;
                    (m.call(0x22a470, &[__t85 as u64, rt::sx(__t86)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t87: u8 = 1u8;
                    let __t88: u32 = 0x5020c00u32;
                    (m.call(0x22a470, &[__t87 as u64, rt::sx(__t88)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t89: u8 = 0u8;
                    let __t90: u32 = 0x6020c00u32;
                    (m.call(0x22a470, &[__t89 as u64, rt::sx(__t90)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t91: u8 = 1u8;
                    let __t92: u32 = 0x6020c00u32;
                    (m.call(0x22a470, &[__t91 as u64, rt::sx(__t92)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t93: u8 = 0u8;
                    let __t94: u32 = 0x7020c00u32;
                    (m.call(0x22a470, &[__t93 as u64, rt::sx(__t94)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t95: u8 = 1u8;
                    let __t96: u32 = 0x7020c00u32;
                    (m.call(0x22a470, &[__t95 as u64, rt::sx(__t96)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t97: u8 = 0u8;
                    let __t98: u32 = 0x10020c00u32;
                    (m.call(0x22a470, &[__t97 as u64, rt::sx(__t98)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t99: u8 = 1u8;
                    let __t100: u32 = 0x10020c00u32;
                    (m.call(0x22a470, &[__t99 as u64, rt::sx(__t100)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t101: u8 = 0u8;
                    let __t102: u32 = 0x11020c00u32;
                    (m.call(0x22a470, &[__t101 as u64, rt::sx(__t102)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t103: u8 = 1u8;
                    let __t104: u32 = 0x11020c00u32;
                    (m.call(0x22a470, &[__t103 as u64, rt::sx(__t104)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t105: u8 = 0u8;
                    let __t106: u32 = 0x12020c00u32;
                    (m.call(0x22a470, &[__t105 as u64, rt::sx(__t106)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t107: u8 = 1u8;
                    let __t108: u32 = 0x12020c00u32;
                    (m.call(0x22a470, &[__t107 as u64, rt::sx(__t108)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t109: u8 = 0u8;
                    let __t110: u32 = 0x13020c00u32;
                    (m.call(0x22a470, &[__t109 as u64, rt::sx(__t110)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t111: u8 = 1u8;
                    let __t112: u32 = 0x13020c00u32;
                    (m.call(0x22a470, &[__t111 as u64, rt::sx(__t112)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t113: u8 = 0u8;
                    let __t114: u32 = 0x14020c00u32;
                    (m.call(0x22a470, &[__t113 as u64, rt::sx(__t114)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t115: u8 = 1u8;
                    let __t116: u32 = 0x14020c00u32;
                    (m.call(0x22a470, &[__t115 as u64, rt::sx(__t116)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t117: u8 = 0u8;
                    let __t118: u32 = 0x15020c00u32;
                    (m.call(0x22a470, &[__t117 as u64, rt::sx(__t118)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t119: u8 = 1u8;
                    let __t120: u32 = 0x15020c00u32;
                    (m.call(0x22a470, &[__t119 as u64, rt::sx(__t120)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t121: u8 = 0u8;
                    let __t122: u32 = 0x16020c00u32;
                    (m.call(0x22a470, &[__t121 as u64, rt::sx(__t122)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t123: u8 = 1u8;
                    let __t124: u32 = 0x16020c00u32;
                    (m.call(0x22a470, &[__t123 as u64, rt::sx(__t124)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t125: u8 = 0u8;
                    let __t126: u32 = 0x17020c00u32;
                    (m.call(0x22a470, &[__t125 as u64, rt::sx(__t126)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t127: u8 = 1u8;
                    let __t128: u32 = 0x17020c00u32;
                    (m.call(0x22a470, &[__t127 as u64, rt::sx(__t128)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
            }
            5i32 => {
                core0_bit = 0u32;
                core1_bit = 0u32;
                tmp = {
                    let __t129: u8 = 0u8;
                    let __t130: u32 = 0x20c00u32;
                    (m.call(0x22a470, &[__t129 as u64, rt::sx(__t130)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t131: u8 = 1u8;
                    let __t132: u32 = 0x20c00u32;
                    (m.call(0x22a470, &[__t131 as u64, rt::sx(__t132)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t133: u8 = 0u8;
                    let __t134: u32 = 0x1020c00u32;
                    (m.call(0x22a470, &[__t133 as u64, rt::sx(__t134)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t135: u8 = 1u8;
                    let __t136: u32 = 0x1020c00u32;
                    (m.call(0x22a470, &[__t135 as u64, rt::sx(__t136)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t137: u8 = 0u8;
                    let __t138: u32 = 0x2020c00u32;
                    (m.call(0x22a470, &[__t137 as u64, rt::sx(__t138)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t139: u8 = 1u8;
                    let __t140: u32 = 0x2020c00u32;
                    (m.call(0x22a470, &[__t139 as u64, rt::sx(__t140)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t141: u8 = 0u8;
                    let __t142: u32 = 0x3020c00u32;
                    (m.call(0x22a470, &[__t141 as u64, rt::sx(__t142)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t143: u8 = 1u8;
                    let __t144: u32 = 0x3020c00u32;
                    (m.call(0x22a470, &[__t143 as u64, rt::sx(__t144)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t145: u8 = 0u8;
                    let __t146: u32 = 0x4020c00u32;
                    (m.call(0x22a470, &[__t145 as u64, rt::sx(__t146)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t147: u8 = 1u8;
                    let __t148: u32 = 0x4020c00u32;
                    (m.call(0x22a470, &[__t147 as u64, rt::sx(__t148)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t149: u8 = 0u8;
                    let __t150: u32 = 0x5020c00u32;
                    (m.call(0x22a470, &[__t149 as u64, rt::sx(__t150)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t151: u8 = 1u8;
                    let __t152: u32 = 0x5020c00u32;
                    (m.call(0x22a470, &[__t151 as u64, rt::sx(__t152)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t153: u8 = 0u8;
                    let __t154: u32 = 0x6020c00u32;
                    (m.call(0x22a470, &[__t153 as u64, rt::sx(__t154)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t155: u8 = 1u8;
                    let __t156: u32 = 0x6020c00u32;
                    (m.call(0x22a470, &[__t155 as u64, rt::sx(__t156)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
                tmp = {
                    let __t157: u8 = 0u8;
                    let __t158: u32 = 0x7020c00u32;
                    (m.call(0x22a470, &[__t157 as u64, rt::sx(__t158)], &[]).0 as u32)
                };
                core0_bit = (core0_bit | tmp);
                tmp = {
                    let __t159: u8 = 1u8;
                    let __t160: u32 = 0x7020c00u32;
                    (m.call(0x22a470, &[__t159 as u64, rt::sx(__t160)], &[]).0 as u32)
                };
                core1_bit = (core1_bit | tmp);
            }
            _ => {}
        }
    }
    {
        let __t161: u32 = 0x504cc0u32;
        let __t162: u32 = core0_bit;
        let __t163: u32 = core1_bit;
        {
            let _ = m.call(
                0x2297c0,
                &[rt::sx(__t161), rt::sx(__t162), rt::sx(__t163)],
                &[],
            );
        }
    };
}

pub(super) fn run_229d50(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        secall_clear_229d50_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u8);
        (0, Ps2F32::ZERO)
    }
}

/// `classSNDSYS::data_divide_set` at `0x22c890` (1488 bytes), from `c_sndsys/22c890_data_divide_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn data_divide_set_22c890(g: &mut dyn Guest, this: u32, pFli: u32, pBuff: u32, flg: u8) -> i32 {
    let mut m = Mem::new(g);
    data_divide_set_22c890_body(&mut m, this, pFli, pBuff, flg)
}

fn data_divide_set_22c890_body(
    m: &mut Mem<'_>,
    this: u32,
    mut pFli: u32,
    mut pBuff: u32,
    mut flg: u8,
) -> i32 {
    let mut Divide_id: u8 = 0u8;
    let mut mem_check: u8 = 0u8;
    let mut pData32: u32 = 0u32;
    let mut pData16: u32 = 0u32;
    let mut pData8: u32 = 0u32;
    let mut pSlot: u32 = 0u32;
    let mut bd_size: u32 = 0u32;
    mem_check = 0u8;
    if ((m.r_u8(pFli.wrapping_add(1 /* FILE_LINK_INFO::mType */)) as i32) == 15i32) {
        if ((m.r_u8(pFli.wrapping_add(2 /* FILE_LINK_INFO::mSub */)) as i32) == 255i32) {
            Divide_id = 7u8;
        } else {
            Divide_id = m.r_u8(pFli.wrapping_add(2 /* FILE_LINK_INFO::mSub */));
        }
    } else {
        Divide_id = {
            let __a = 0x4b0d60u32
                .wrapping_add((m.r_u8(pFli.wrapping_add(1 /* FILE_LINK_INFO::mType */)) as u32));
            m.r_u8(__a)
        };
    }
    if ((flg as i32) == 1i32) {
        Divide_id = 7u8;
    }
    m.w_u8(
        this.wrapping_add(0x3175 /* classSNDSYS::mDivide_rno */),
        0u8,
    );
    's0: {
        match (Divide_id as i32) {
            0i32 => {
                pSlot = (this/* classSNDSYS::mSlot */).wrapping_add(
                    (m.r_u8(pFli.wrapping_add(3 /* FILE_LINK_INFO::mNo */)) as u32)
                        .wrapping_mul(0x48),
                );
                {
                    let __a = pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */);
                    let __v = (m.r_u8(pFli.wrapping_add(3 /* FILE_LINK_INFO::mNo */)) as i8);
                    m.w_i8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1c /* SLOT_MANAGER::m1c */);
                    let __v = m.r_u8(pFli.wrapping_add(1 /* FILE_LINK_INFO::mType */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1d /* SLOT_MANAGER::m1d */);
                    let __v = m.r_u8(pFli.wrapping_add(2 /* FILE_LINK_INFO::mSub */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1e /* SLOT_MANAGER::m1e */);
                    let __v = m.r_u8(pFli.wrapping_add(3 /* FILE_LINK_INFO::mNo */));
                    m.w_u8(__a, __v);
                }
                pData32 = pBuff;
                pData16 = pBuff;
                pData8 = pBuff;
                {
                    let __a = pSlot.wrapping_add(0xc /* SLOT_MANAGER::mC */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x2c /* SLOT_MANAGER::m2c */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                m.w_u32(pSlot.wrapping_add(0x38 /* SLOT_MANAGER::m38 */), 128u32);
                {
                    let __a = pSlot.wrapping_add(0x3c /* SLOT_MANAGER::m3c */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x40 /* SLOT_MANAGER::m40 */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x44 /* SLOT_MANAGER::m44 */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot /* SLOT_MANAGER::m0 */;
                    let __v = (m.r_u16(pData16) as u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(4 /* SLOT_MANAGER::m4 */);
                    let __v = (m.r_u16(pData16.wrapping_add(2)) as u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x10 /* SLOT_MANAGER::m10 */);
                    let __v = ({
                        pData8 = pData8.wrapping_add(
                            m.r_u32(pSlot.wrapping_add(0x38 /* SLOT_MANAGER::m38 */)),
                        );
                        let __t1: u32 = pData8;
                        __t1
                    } as u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x14 /* SLOT_MANAGER::m14 */);
                    let __v = ({
                        pData8 = pData8.wrapping_add(
                            m.r_u32(pSlot.wrapping_add(0x3c /* SLOT_MANAGER::m3c */)),
                        );
                        let __t2: u32 = pData8;
                        __t2
                    } as u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x18 /* SLOT_MANAGER::m18 */);
                    let __v = (pData8
                        .wrapping_add(m.r_u32(pSlot.wrapping_add(0x40 /* SLOT_MANAGER::m40 */)))
                        as u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(8 /* SLOT_MANAGER::m8 */);
                    let __v = {
                        let __a = (this.wrapping_add(0x3090 /* classSNDSYS::m3090 */))
                            .wrapping_add(
                                (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as u32)
                                    .wrapping_mul(4),
                            );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x28 /* SLOT_MANAGER::m28 */);
                    let __v = {
                        let __a = (this.wrapping_add(0x30a0 /* classSNDSYS::m30a0 */))
                            .wrapping_add(
                                (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as u32)
                                    .wrapping_mul(4),
                            );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x30 /* SLOT_MANAGER::m30 */);
                    let __v = m.r_u32(this.wrapping_add(0x3180 /* classSNDSYS::m3180 */));
                    m.w_u32(__a, __v);
                }
                m.w_u8(pSlot.wrapping_add(0x20 /* SLOT_MANAGER::mType */), 0u8);
                {
                    let __a = pSlot.wrapping_add(0x24 /* SLOT_MANAGER::m24 */);
                    let __v = ((m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */)))
                        .wrapping_shr(8u32))
                    .wrapping_add(
                        (((m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */)) & 255u32)
                            != 0u32) as u32),
                    );
                    m.w_u32(__a, __v);
                }
                if (m.r_u32(pSlot.wrapping_add(0xc /* SLOT_MANAGER::mC */)) > 0x1000u32) {
                    mem_check = (((mem_check as i32) | 1i32) as u8);
                }
                if (m.r_u32(pSlot.wrapping_add(0x2c /* SLOT_MANAGER::m2c */)) > 0x1200u32) {
                    mem_check = (((mem_check as i32) | 4i32) as u8);
                }
                if (m.r_u32(pSlot.wrapping_add(0x24 /* SLOT_MANAGER::m24 */))
                    > m.r_u32(this.wrapping_add(0x317c /* classSNDSYS::m317c */)))
                {
                    mem_check = (((mem_check as i32) | 16i32) as u8);
                }
            }
            4i32 | 5i32 => {
                pSlot = (this/* classSNDSYS::mSlot */)
                    .wrapping_add((Divide_id as u32).wrapping_mul(0x48));
                m.w_i8(
                    pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */),
                    (Divide_id as i8),
                );
                {
                    let __a = pSlot.wrapping_add(0x1c /* SLOT_MANAGER::m1c */);
                    let __v = m.r_u8(pFli.wrapping_add(1 /* FILE_LINK_INFO::mType */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1d /* SLOT_MANAGER::m1d */);
                    let __v = m.r_u8(pFli.wrapping_add(2 /* FILE_LINK_INFO::mSub */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1e /* SLOT_MANAGER::m1e */);
                    let __v = m.r_u8(pFli.wrapping_add(3 /* FILE_LINK_INFO::mNo */));
                    m.w_u8(__a, __v);
                }
                pData32 = pBuff;
                m.w_u32(pSlot.wrapping_add(0x38 /* SLOT_MANAGER::m38 */), 128u32);
                {
                    let __a = pSlot.wrapping_add(0xc /* SLOT_MANAGER::mC */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x2c /* SLOT_MANAGER::m2c */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x3c /* SLOT_MANAGER::m3c */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x40 /* SLOT_MANAGER::m40 */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x44 /* SLOT_MANAGER::m44 */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                pData8 = pBuff;
                pData8 =
                    pData8.wrapping_add(m.r_u32(pSlot.wrapping_add(0x38 /* SLOT_MANAGER::m38 */)));
                m.w_u32(
                    pSlot.wrapping_add(0x10 /* SLOT_MANAGER::m10 */),
                    (pData8 as u32),
                );
                pData8 =
                    pData8.wrapping_add(m.r_u32(pSlot.wrapping_add(0x3c /* SLOT_MANAGER::m3c */)));
                m.w_u32(
                    pSlot.wrapping_add(0x14 /* SLOT_MANAGER::m14 */),
                    (pData8 as u32),
                );
                pData8 =
                    pData8.wrapping_add(m.r_u32(pSlot.wrapping_add(0x40 /* SLOT_MANAGER::m40 */)));
                m.w_u32(
                    pSlot.wrapping_add(0x18 /* SLOT_MANAGER::m18 */),
                    (pData8 as u32),
                );
                {
                    let __a = pSlot.wrapping_add(8 /* SLOT_MANAGER::m8 */);
                    let __v = {
                        let __a = (this.wrapping_add(0x2fd0 /* classSNDSYS::m2fd0 */))
                            .wrapping_add(
                                (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as u32)
                                    .wrapping_mul(4),
                            );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x28 /* SLOT_MANAGER::m28 */);
                    let __v = {
                        let __a = (this.wrapping_add(0x30a0 /* classSNDSYS::m30a0 */))
                            .wrapping_add(
                                (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as u32)
                                    .wrapping_mul(4),
                            );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x30 /* SLOT_MANAGER::m30 */);
                    let __v = {
                        let __a = 0x458700u32.wrapping_add(
                            (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as u32)
                                .wrapping_mul(4),
                        );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                m.w_u8(pSlot.wrapping_add(0x20 /* SLOT_MANAGER::mType */), 1u8);
                if (m.r_u32(pSlot.wrapping_add(0xc /* SLOT_MANAGER::mC */)) > 0x800u32) {
                    mem_check = (((mem_check as i32) | 2i32) as u8);
                }
                if (m.r_u32(pSlot.wrapping_add(0x2c /* SLOT_MANAGER::m2c */)) > 0x1200u32) {
                    mem_check = (((mem_check as i32) | 4i32) as u8);
                }
                's1: {
                    match (Divide_id as i32) {
                        4i32 => {
                            bd_size = 0x1ac00u32;
                        }
                        5i32 => {
                            bd_size = 0x18400u32;
                        }
                        _ => {}
                    }
                }
                if (m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */)) > bd_size) {
                    mem_check = (((mem_check as i32) | 8i32) as u8);
                }
            }
            9i32 | 10i32 | 11i32 | 6i32 | 7i32 | 8i32 | 12i32 | 13i32 | 254i32 | 14i32 | 15i32 => {
                pSlot = (this/* classSNDSYS::mSlot */).wrapping_add(
                    (m.r_u8(this.wrapping_add(0x3176 /* classSNDSYS::mDivide_cnt */)) as u32)
                        .wrapping_mul(0x48),
                );
                {
                    let __a = pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */);
                    let __v =
                        (m.r_u8(this.wrapping_add(0x3176 /* classSNDSYS::mDivide_cnt */)) as i8);
                    m.w_i8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1c /* SLOT_MANAGER::m1c */);
                    let __v = m.r_u8(pFli.wrapping_add(1 /* FILE_LINK_INFO::mType */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1d /* SLOT_MANAGER::m1d */);
                    let __v = m.r_u8(pFli.wrapping_add(2 /* FILE_LINK_INFO::mSub */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x1e /* SLOT_MANAGER::m1e */);
                    let __v = m.r_u8(pFli.wrapping_add(3 /* FILE_LINK_INFO::mNo */));
                    m.w_u8(__a, __v);
                }
                pData32 = pBuff;
                m.w_u32(pSlot.wrapping_add(0x38 /* SLOT_MANAGER::m38 */), 128u32);
                {
                    let __a = pSlot.wrapping_add(0xc /* SLOT_MANAGER::mC */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x2c /* SLOT_MANAGER::m2c */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x3c /* SLOT_MANAGER::m3c */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x40 /* SLOT_MANAGER::m40 */);
                    let __v = m.r_u32(pData32.wrapping_add(4));
                    m.w_u32(__a, __v);
                }
                pData32 = pData32.wrapping_add(4);
                pData32 = pData32.wrapping_add(4);
                {
                    let __a = pSlot.wrapping_add(0x44 /* SLOT_MANAGER::m44 */);
                    let __v = m.r_u32(pData32);
                    m.w_u32(__a, __v);
                }
                pData8 = pBuff;
                pData8 =
                    pData8.wrapping_add(m.r_u32(pSlot.wrapping_add(0x38 /* SLOT_MANAGER::m38 */)));
                m.w_u32(
                    pSlot.wrapping_add(0x10 /* SLOT_MANAGER::m10 */),
                    (pData8 as u32),
                );
                pData8 =
                    pData8.wrapping_add(m.r_u32(pSlot.wrapping_add(0x3c /* SLOT_MANAGER::m3c */)));
                m.w_u32(
                    pSlot.wrapping_add(0x14 /* SLOT_MANAGER::m14 */),
                    (pData8 as u32),
                );
                pData8 =
                    pData8.wrapping_add(m.r_u32(pSlot.wrapping_add(0x40 /* SLOT_MANAGER::m40 */)));
                m.w_u32(
                    pSlot.wrapping_add(0x18 /* SLOT_MANAGER::m18 */),
                    (pData8 as u32),
                );
                {
                    let __a = pSlot.wrapping_add(8 /* SLOT_MANAGER::m8 */);
                    let __v = {
                        let __a = (this.wrapping_add(0x2fd0 /* classSNDSYS::m2fd0 */))
                            .wrapping_add(
                                (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as u32)
                                    .wrapping_mul(4),
                            );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x28 /* SLOT_MANAGER::m28 */);
                    let __v = {
                        let __a = (this.wrapping_add(0x30a0 /* classSNDSYS::m30a0 */))
                            .wrapping_add(
                                (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as u32)
                                    .wrapping_mul(4),
                            );
                        m.r_u32(__a)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __a = pSlot.wrapping_add(0x30 /* SLOT_MANAGER::m30 */);
                    let __v = m.r_u32(this.wrapping_add(0x3180 /* classSNDSYS::m3180 */));
                    m.w_u32(__a, __v);
                }
                m.w_u8(pSlot.wrapping_add(0x20 /* SLOT_MANAGER::mType */), 2u8);
                {
                    let __a = pSlot.wrapping_add(0x24 /* SLOT_MANAGER::m24 */);
                    let __v = ((m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */)))
                        .wrapping_shr(8u32))
                    .wrapping_add(
                        (((m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */)) & 255u32)
                            != 0u32) as u32),
                    );
                    m.w_u32(__a, __v);
                }
                if (m.r_u32(pSlot.wrapping_add(0xc /* SLOT_MANAGER::mC */)) > 0x800u32) {
                    mem_check = (((mem_check as i32) | 2i32) as u8);
                }
                if (m.r_u32(pSlot.wrapping_add(0x2c /* SLOT_MANAGER::m2c */)) > 0x1200u32) {
                    mem_check = (((mem_check as i32) | 4i32) as u8);
                }
                if (m.r_u32(pSlot.wrapping_add(0x24 /* SLOT_MANAGER::m24 */))
                    > m.r_u32(this.wrapping_add(0x317c /* classSNDSYS::m317c */)))
                {
                    mem_check = (((mem_check as i32) | 16i32) as u8);
                }
                if ((m.r_u32(this.wrapping_add(0x3180 /* classSNDSYS::m3180 */)))
                    .wrapping_add(m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */)))
                    >= 0x1f8000u32)
                {
                    mem_check = (((mem_check as i32) | 16i32) as u8);
                    {
                        let __t3: u32 = 0x49f3d0u32;
                        let __t4: u32 = ((m
                            .r_u32(this.wrapping_add(0x3180 /* classSNDSYS::m3180 */)))
                        .wrapping_add(m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */))))
                        .wrapping_sub(0x1f8000u32);
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t3), rt::sx(__t4)], &[]);
                        }
                    };
                    if (0x1f8000u32.wrapping_sub(
                        (m.r_u32(this.wrapping_add(0x3180 /* classSNDSYS::m3180 */))).wrapping_add(
                            m.r_u32(pSlot.wrapping_add(0x34 /* SLOT_MANAGER::m34 */)),
                        ),
                    ) < 0x1000u32)
                    {
                        {
                            let __t5: u32 = 0x49f3f0u32;
                            {
                                let _ = m.call(0x126f60, &[rt::sx(__t5)], &[]);
                            }
                        };
                    }
                }
            }
            _ => {}
        }
    }
    if ((m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as i32) == 48i32) {
        m.w_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */), (-1i8));
        m.w_u8(pSlot.wrapping_add(0x1c /* SLOT_MANAGER::m1c */), 255u8);
        m.w_u8(pSlot.wrapping_add(0x1d /* SLOT_MANAGER::m1d */), 255u8);
        m.w_u8(pSlot.wrapping_add(0x1e /* SLOT_MANAGER::m1e */), 255u8);
        m.w_i32(
            this.wrapping_add(0x31c0 /* classSNDSYS::mDivide_id */),
            (-1i32),
        );
        return (-1i32);
    }
    if ((mem_check as i32) == 0i32) {
        {
            let __a = this.wrapping_add(0x31c0 /* classSNDSYS::mDivide_id */);
            let __v = (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as i32);
            m.w_i32(__a, __v);
        }
        return (m.r_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */)) as i32);
    }
    m.w_i8(pSlot.wrapping_add(0x1f /* SLOT_MANAGER::m1f */), (-1i8));
    m.w_u8(pSlot.wrapping_add(0x1c /* SLOT_MANAGER::m1c */), 255u8);
    m.w_u8(pSlot.wrapping_add(0x1d /* SLOT_MANAGER::m1d */), 255u8);
    m.w_u8(pSlot.wrapping_add(0x1e /* SLOT_MANAGER::m1e */), 255u8);
    m.w_i32(
        this.wrapping_add(0x31c0 /* classSNDSYS::mDivide_id */),
        (-1i32),
    );
    return (-1i32);
}

pub(super) fn run_22c890(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(data_divide_set_22c890_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u8,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `classSNDSYS::system` at `0x22cf50` (64 bytes), from `c_sndsys/22cf50_system.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn system_22cf50(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    system_22cf50_body(&mut m, this)
}

fn system_22cf50_body(m: &mut Mem<'_>, this: u32) {
    let mut self_: u32 = 0u32;
    self_ = this;
    m.w_u8(self_.wrapping_add(0x3170), 0u8);
    let _ = {
        let __t1: u32 = self_;
        (m.call(0x228f40, &[rt::sx(__t1)], &[]).0 as i32)
    };
    if (m.r_i32(self_.wrapping_add(0x3200)) != 0i32) {
        {
            let __t2: u32 = self_;
            {
                let _ = m.call(0x22c5f0, &[rt::sx(__t2)], &[]);
            }
        };
    }
    return;
}

pub(super) fn run_22cf50(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        system_22cf50_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classSNDSYS::init` at `0x22cf90` (1572 bytes), from `c_sndsys/22cf90_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_22cf90(g: &mut dyn Guest, this: u32, mode: u32) {
    let mut m = Mem::new(g);
    init_22cf90_body(&mut m, this, mode)
}

fn init_22cf90_body(m: &mut Mem<'_>, this: u32, mut mode: u32) {
    let mut cnt0: u32 = 0u32;
    let mut rev_num: u32 = 0u32;
    's0: {
        let __entry: usize = match mode {
            0u32 => 0,
            1u32 => 1,
            2u32 => 2,
            3u32 => 3,
            4u32 => 4,
            5u32 => 5,
            6u32 => 6,
            _ => 7,
        };
        if __entry <= 0 {
            {
                let __t1: u32 = this;
                {
                    let _ = m.call(0x2299c0, &[rt::sx(__t1)], &[]);
                }
            };
            {
                let __t2: u32 = this;
                let __t3: i32 = 255i32;
                let __t4: i32 = (-1i32);
                let __t5: i32 = (-1i32);
                {
                    let _ = m.call(
                        0x229890,
                        &[
                            rt::sx(__t2),
                            __t3 as i64 as u64,
                            __t4 as i64 as u64,
                            __t5 as i64 as u64,
                        ],
                        &[],
                    );
                }
            };
            {
                let __t6: u32 = this;
                let __t7: u32 = 1u32;
                {
                    let _ = m.call(0x229820, &[rt::sx(__t6), rt::sx(__t7)], &[]);
                }
            };
            {
                let __t8: u32 = this;
                let __t9: u32 = 0xffffffu32;
                let __t10: u32 = 0xffffffu32;
                {
                    let _ = m.call(0x229800, &[rt::sx(__t8), rt::sx(__t9), rt::sx(__t10)], &[]);
                }
            };
            m.w_u32(
                this.wrapping_add(0x3188 /* classSNDSYS::m3188 */),
                0xffff00u32,
            );
            m.w_u32(
                this.wrapping_add(0x318c /* classSNDSYS::m318c */),
                0xffffffu32,
            );
            {
                let __t11: u32 = this;
                let __t12: u32 = 1u32;
                {
                    let _ = m.call(0x229790, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                }
            };
            {
                let __t13: u32 = this;
                let __t14: u8 = 128u8;
                {
                    let _ = m.call(0x22ce60, &[rt::sx(__t13), __t14 as u64], &[]);
                }
            };
            m.w_i32(
                this.wrapping_add(0x3194 /* classSNDSYS::m3194 */),
                0x41200000i32,
            );
            m.w_i32(this.wrapping_add(0x31cc /* classSNDSYS::m31cc */), 0i32);
            m.w_i32(this.wrapping_add(0x31d0 /* classSNDSYS::m31d0 */), 0i32);
            m.w_u8(this.wrapping_add(0x3204 /* classSNDSYS::m3204 */), 1u8);
            m.w_i32(this.wrapping_add(0x31bc /* classSNDSYS::m31bc */), 0i32);
            m.w_u8(this.wrapping_add(0x3205 /* classSNDSYS::m3205 */), 255u8);
            m.w_u8(this.wrapping_add(0x3206 /* classSNDSYS::m3206 */), 0u8);
            m.w_u8(this.wrapping_add(0x3208 /* classSNDSYS::m3208 */), 0u8);
            m.w_u8(this.wrapping_add(0x3207 /* classSNDSYS::m3207 */), 0u8);
            break 's0;
        }
        if __entry <= 1 {
            {
                let __t15: u32 = this;
                let __t16: u32 = 0u32;
                let __t17: u32 = 0u32;
                let __t18: u32 = 0u32;
                let __t19: u32 = 0u32;
                {
                    let _ = m.call(
                        0x229940,
                        &[
                            rt::sx(__t15),
                            rt::sx(__t16),
                            rt::sx(__t17),
                            rt::sx(__t18),
                            rt::sx(__t19),
                        ],
                        &[],
                    );
                }
            };
            {
                let __t20: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t20 as i64 as u64], &[]);
                }
            };
            {
                let __t21: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t21 as i64 as u64], &[]);
                }
            };
            {
                let __t22: u32 = this;
                let __t23: u32 = 1u32;
                let __t24: u32 = 4u32;
                let __t25: u32 = 0u32;
                let __t26: u32 = 0u32;
                {
                    let _ = m.call(
                        0x229940,
                        &[
                            rt::sx(__t22),
                            rt::sx(__t23),
                            rt::sx(__t24),
                            rt::sx(__t25),
                            rt::sx(__t26),
                        ],
                        &[],
                    );
                }
            };
            {
                let __t27: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t27 as i64 as u64], &[]);
                }
            };
            {
                let __t28: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t28 as i64 as u64], &[]);
                }
            };
            {
                let __t29: u32 = this;
                let __t30: u32 = 0xc00u32;
                let __t31: u32 = 0xfcfu32;
                {
                    let _ = m.call(
                        0x2297e0,
                        &[rt::sx(__t29), rt::sx(__t30), rt::sx(__t31)],
                        &[],
                    );
                }
            };
            cnt0 = 0u32;
            'l1: loop {
                m.step();
                if !(cnt0 < 48u32) {
                    break;
                }
                m.w_u32(
                    (this.wrapping_add(0x2fd0 /* classSNDSYS::mpBuf */))
                        .wrapping_add(cnt0.wrapping_mul(4)),
                    0x507f00u32.wrapping_add(cnt0.wrapping_mul(0x800)),
                );
                {
                    let __a = (this.wrapping_add(0x30a0 /* classSNDSYS::mpWork */))
                        .wrapping_add(cnt0.wrapping_mul(4));
                    let __v = {
                        let __t32: i32 = 0x1200i32;
                        (m.call(0x117018, &[__t32 as i64 as u64], &[]).0 as u32)
                    };
                    m.w_u32(__a, __v);
                }
                cnt0 = cnt0.wrapping_add(1u32);
            }
            's1: {
                match (m.call(0x121050, &[], &[]).0 as i32) {
                    20i32 => {
                        m.w_i32(
                            this.wrapping_add(0x319c /* classSNDSYS::mTrans_size */),
                            0x4000i32,
                        );
                    }
                    18i32 => {
                        m.w_i32(
                            this.wrapping_add(0x319c /* classSNDSYS::mTrans_size */),
                            0x4000i32,
                        );
                    }
                    _ => {
                        m.w_i32(
                            this.wrapping_add(0x319c /* classSNDSYS::mTrans_size */),
                            0x4000i32,
                        );
                    }
                }
            }
            {
                let __a = this.wrapping_add(0x3198 /* classSNDSYS::mpTrans */);
                let __v = {
                    let __t33: i32 =
                        m.r_i32(this.wrapping_add(0x319c /* classSNDSYS::mTrans_size */));
                    (m.call(0x117018, &[__t33 as i64 as u64], &[]).0 as u32)
                };
                m.w_u32(__a, __v);
            }
            {
                let __a = this.wrapping_add(0x31b8 /* classSNDSYS::m31b8 */);
                let __v = {
                    let __t34: i32 = 0x4000i32;
                    (m.call(0x117018, &[__t34 as i64 as u64], &[]).0 as u32)
                };
                m.w_u32(__a, __v);
            }
            m.w_u8(this.wrapping_add(0x3176 /* classSNDSYS::mSlot_num */), 7u8);
            m.w_i32(
                this.wrapping_add(0x317c /* classSNDSYS::mUsed */),
                0x1bfci32,
            );
            m.w_i32(
                this.wrapping_add(0x3180 /* classSNDSYS::mFree */),
                0x38400i32,
            );
            m.w_u32(
                this.wrapping_add(0x31b0 /* classSNDSYS::m31b0 */),
                0x51ff00u32,
            );
            cnt0 = 48u32;
            'l1: loop {
                m.step();
                'c1: {
                    cnt0 = cnt0.wrapping_sub(1u32);
                    m.w_i8(
                        (((this/* classSNDSYS::mSlot */).wrapping_add(cnt0.wrapping_mul(0x48)))
                            .wrapping_add(0x1c /* __anon_rec1::b */))
                        .wrapping_add(3 /* __anon_rec2::mKind */),
                        (-1i8),
                    );
                    m.w_i32(
                        ((this/* classSNDSYS::mSlot */).wrapping_add(cnt0.wrapping_mul(0x48)))
                            .wrapping_add(0x1c /* __anon_rec1::mId */),
                        (-1i32),
                    );
                }
                if !(cnt0 != 0) {
                    break;
                }
            }
            m.w_u8(this.wrapping_add(0x3171 /* classSNDSYS::m3171 */), 0u8);
            m.w_u8(this.wrapping_add(0x3177 /* classSNDSYS::m3177 */), 0u8);
            break 's0;
        }
        if __entry <= 2 {
            {
                let __t35: u32 = this;
                let __t36: u8 = m.r_u8(this.wrapping_add(0x3172 /* classSNDSYS::mPl_flag0 */));
                {
                    let _ = m.call(0x22ce60, &[rt::sx(__t35), __t36 as u64], &[]);
                }
            };
            break 's0;
        }
        if __entry <= 3 {
            m.w_i32(this.wrapping_add(0x31bc /* classSNDSYS::m31bc */), 0i32);
            m.w_u8(this.wrapping_add(0x3205 /* classSNDSYS::m3205 */), 255u8);
            m.w_u8(this.wrapping_add(0x3206 /* classSNDSYS::m3206 */), 0u8);
            m.w_u8(this.wrapping_add(0x3207 /* classSNDSYS::m3207 */), 0u8);
        }
        if __entry <= 4 {
            's1: {
                match (m.r_u16(0x4be2e8u32) as i32) {
                    16i32 | 96i32 | 64i32 | 65i32 | 66i32 | 67i32 | 186i32 | 17i32 | 97i32
                    | 196i32 => {
                        rev_num = 22u32;
                    }
                    229i32 | 233i32 | 238i32 | 179i32 | 180i32 | 181i32 | 243i32 => {
                        rev_num = 6u32;
                    }
                    18i32 | 98i32 => {
                        rev_num = 16u32;
                    }
                    239i32 | 146i32 | 257i32 | 264i32 | 265i32 | 128i32 | 129i32 | 130i32
                    | 183i32 | 189i32 => {
                        rev_num = 10u32;
                    }
                    227i32 => {
                        if ((m.r_i16(0x4be2e0u32) as i32) == 0i32) {
                            rev_num = 10u32;
                        } else {
                            rev_num = 6u32;
                        }
                    }
                    19i32 | 99i32 => {
                        rev_num = 8u32;
                    }
                    _ => {
                        rev_num = 0u32;
                    }
                }
            }
            {
                let __t37: u32 = this;
                let __t38: u32 = 0u32;
                let __t39: u32 = 0u32;
                let __t40: u32 = 0u32;
                let __t41: u32 = 0u32;
                {
                    let _ = m.call(
                        0x229940,
                        &[
                            rt::sx(__t37),
                            rt::sx(__t38),
                            rt::sx(__t39),
                            rt::sx(__t40),
                            rt::sx(__t41),
                        ],
                        &[],
                    );
                }
            };
            {
                let __t42: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t42 as i64 as u64], &[]);
                }
            };
            {
                let __t43: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t43 as i64 as u64], &[]);
                }
            };
            {
                let __t44: u32 = this;
                let __t45: u32 = 1u32;
                let __t46: u32 = 4u32;
                let __t47: u32 = rev_num;
                let __t48: u32 = rev_num;
                {
                    let _ = m.call(
                        0x229940,
                        &[
                            rt::sx(__t44),
                            rt::sx(__t45),
                            rt::sx(__t46),
                            rt::sx(__t47),
                            rt::sx(__t48),
                        ],
                        &[],
                    );
                }
            };
            {
                let __t49: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t49 as i64 as u64], &[]);
                }
            };
            {
                let __t50: i32 = 0i32;
                {
                    let _ = m.call(0x101130, &[__t50 as i64 as u64], &[]);
                }
            };
            {
                let __t51: u32 = 0x504cc0u32;
                let __t52: i32 = ({
                    let __a = 0x4668c0u32.wrapping_add((m.r_u8(0x55140au32) as u32));
                    m.r_u8(__a)
                } as i32);
                let __t53: i32 = (-1i32);
                let __t54: i32 = (-1i32);
                {
                    let _ = m.call(
                        0x229890,
                        &[
                            rt::sx(__t51),
                            __t52 as i64 as u64,
                            __t53 as i64 as u64,
                            __t54 as i64 as u64,
                        ],
                        &[],
                    );
                }
            };
            m.w_i16(this.wrapping_add(0x320a /* classSNDSYS::m320a */), 0i16);
            if ((m.r_u8(0x507ec8u32) as i32) == 0i32) {
                {
                    let __t55: u8 = 1u8;
                    {
                        let _ = m.call(0x229d50, &[__t55 as u64], &[]);
                    }
                };
                {
                    let __t56: u32 = this;
                    let __t57: u32 = 1u32;
                    {
                        let _ = m.call(0x229790, &[rt::sx(__t56), rt::sx(__t57)], &[]);
                    }
                };
                cnt0 = 64u32;
                'l1: loop {
                    m.step();
                    'c1: {
                        cnt0 = cnt0.wrapping_sub(1u32);
                        m.w_u8(
                            ((this.wrapping_add(0xd80 /* classSNDSYS::mVoice */))
                                .wrapping_add(cnt0.wrapping_mul(0x50)))
                            .wrapping_add(0x2c /* SND_VOICE::mFlag */),
                            0u8,
                        );
                    }
                    if !(cnt0 != 0) {
                        break;
                    }
                }
                cnt0 = 0u32;
                'l1: loop {
                    m.step();
                    if !(cnt0 < 8u32) {
                        break;
                    }
                    let _ = {
                        let __t58: u32 = (this.wrapping_add(0x2390 /* classSNDSYS::mReq */))
                            .wrapping_add(cnt0.wrapping_mul(0x40));
                        let __t59: i32 = 0i32;
                        let __t60: u32 = 0x40u32;
                        (m.call(
                            0x125d58,
                            &[rt::sx(__t58), __t59 as i64 as u64, rt::sx(__t60)],
                            &[],
                        )
                        .0 as u32)
                    };
                    cnt0 = cnt0.wrapping_add(1u32);
                }
                cnt0 = 24u32;
                'l1: loop {
                    m.step();
                    if !(cnt0 < 48u32) {
                        break;
                    }
                    let _ = {
                        let __t61: u32 = (this.wrapping_add(0x2390 /* classSNDSYS::mReq */))
                            .wrapping_add(cnt0.wrapping_mul(0x40));
                        let __t62: i32 = 0i32;
                        let __t63: u32 = 0x40u32;
                        (m.call(
                            0x125d58,
                            &[rt::sx(__t61), __t62 as i64 as u64, rt::sx(__t63)],
                            &[],
                        )
                        .0 as u32)
                    };
                    cnt0 = cnt0.wrapping_add(1u32);
                }
                cnt0 = 7u32;
                'l1: loop {
                    m.step();
                    'c1: {
                        m.w_i8(
                            (((this/* classSNDSYS::mSlot */)
                                .wrapping_add(cnt0.wrapping_mul(0x48)))
                            .wrapping_add(0x1c /* __anon_rec1::b */))
                            .wrapping_add(3 /* __anon_rec2::mKind */),
                            (-1i8),
                        );
                        m.w_i32(
                            ((this/* classSNDSYS::mSlot */).wrapping_add(cnt0.wrapping_mul(0x48)))
                                .wrapping_add(0x1c /* __anon_rec1::mId */),
                            (-1i32),
                        );
                        cnt0 = cnt0.wrapping_add(1u32);
                    }
                    if !(cnt0 < 48u32) {
                        break;
                    }
                }
                m.w_u8(this.wrapping_add(0x3176 /* classSNDSYS::mSlot_num */), 7u8);
                m.w_i32(
                    this.wrapping_add(0x317c /* classSNDSYS::mUsed */),
                    0x1bfci32,
                );
                m.w_i32(
                    this.wrapping_add(0x3180 /* classSNDSYS::mFree */),
                    0x38400i32,
                );
                m.w_i32(this.wrapping_add(0x3200 /* classSNDSYS::m3200 */), 0i32);
            }
            break 's0;
        }
        if __entry <= 5 {
            cnt0 = 48u32;
            'l1: loop {
                m.step();
                'c1: {
                    cnt0 = cnt0.wrapping_sub(1u32);
                    let _ = {
                        let __t64: u32 = (this.wrapping_add(0x2390 /* classSNDSYS::mReq */))
                            .wrapping_add(cnt0.wrapping_mul(0x40));
                        let __t65: i32 = 0i32;
                        let __t66: u32 = 0x40u32;
                        (m.call(
                            0x125d58,
                            &[rt::sx(__t64), __t65 as i64 as u64, rt::sx(__t66)],
                            &[],
                        )
                        .0 as u32)
                    };
                }
                if !(cnt0 != 0) {
                    break;
                }
            }
            break 's0;
        }
        if __entry <= 6 {
            cnt0 = 7u32;
            'l1: loop {
                m.step();
                if !(cnt0 < 48u32) {
                    break;
                }
                if ((m.r_u8(
                    ((this/* classSNDSYS::mSlot */).wrapping_add(cnt0.wrapping_mul(0x48)))
                        .wrapping_add(0x1c /* __anon_rec1::b */), /* __anon_rec2::mStat */
                ) as i32)
                    == 2i32)
                {
                    m.w_i8(
                        (((this/* classSNDSYS::mSlot */).wrapping_add(cnt0.wrapping_mul(0x48)))
                            .wrapping_add(0x1c /* __anon_rec1::b */))
                        .wrapping_add(3 /* __anon_rec2::mKind */),
                        (-1i8),
                    );
                    m.w_i32(
                        ((this/* classSNDSYS::mSlot */).wrapping_add(cnt0.wrapping_mul(0x48)))
                            .wrapping_add(0x1c /* __anon_rec1::mId */),
                        (-1i32),
                    );
                    {
                        let __t67 = this.wrapping_add(0x3176 /* classSNDSYS::mSlot_num */);
                        {
                            let __a = __t67;
                            let __v = ((m.r_u8(__t67) as i32).wrapping_sub(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let __t68 = this.wrapping_add(0x3180 /* classSNDSYS::mFree */);
                        {
                            let __a = __t68;
                            let __v = (m.r_i32(__t68)).wrapping_sub(
                                (m.r_i32(
                                    ((this/* classSNDSYS::mSlot */)
                                        .wrapping_add(cnt0.wrapping_mul(0x48)))
                                    .wrapping_add(0x24 /* SND_SLOT::mSize */),
                                ))
                                .wrapping_shl(8u32),
                            );
                            m.w_i32(__a, __v);
                        }
                    }
                    {
                        let __t69 = this.wrapping_add(0x317c /* classSNDSYS::mUsed */);
                        {
                            let __a = __t69;
                            let __v = (m.r_i32(__t69)).wrapping_add(
                                m.r_i32(
                                    ((this/* classSNDSYS::mSlot */)
                                        .wrapping_add(cnt0.wrapping_mul(0x48)))
                                    .wrapping_add(0x24 /* SND_SLOT::mSize */),
                                ),
                            );
                            m.w_i32(__a, __v);
                        }
                    }
                }
                cnt0 = cnt0.wrapping_add(1u32);
            }
            break 's0;
        }
    }
}

pub(super) fn run_22cf90(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_22cf90_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}
