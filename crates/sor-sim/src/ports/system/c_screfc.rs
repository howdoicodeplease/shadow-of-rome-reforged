//! Draft translations of `c_screfc` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSCREFC::screen_capture` at `0x2bbf60` (3656 bytes), from `c_screfc/2bbf60_screen_capture.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn screen_capture_2bbf60(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    screen_capture_2bbf60_body(&mut m, this)
}

fn screen_capture_2bbf60_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x400);
    let mut ofs: u32 = 0u32;
    let mut j: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut j_2: u32 = 0u32;
    let mut j_3: u32 = 0u32;
    ofs = (rt::div_s32(
        (1i32.wrapping_shl({
            let __t1: u32 = this;
            let __t2: i32 = 0x100i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t1), __t2 as i64 as u64],
                &[],
            )
            .0 as u32)
        }))
        .wrapping_mul(1i32.wrapping_shl({
            let __t3: u32 = this;
            let __t4: i32 = 112i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t3), __t4 as i64 as u64],
                &[],
            )
            .0 as u32)
        })),
        0x800i32,
    ) as u32);
    {
        let __t5: u32 = this;
        let __t6: u32 = 0u32;
        let __t7: u32 = 1u32;
        let __t8: u64 = 14u64;
        screen_capture_2bbf60__screfc_pkt_open(m, __t5, __t6, __t7, __t8)
    };
    {
        let __t9: u32 = this;
        let __t14: u64 = ((((({
            let __t10: u32 = this;
            let __t11: i32 = 224i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t10), __t11 as i64 as u64],
                &[],
            )
            .0 as u32)
        } as u64)
            .wrapping_shl(30u32)
            | (({
                let __t12: u32 = this;
                let __t13: i32 = 0x200i32;
                (super::lcall(
                    m,
                    fp,
                    0x400,
                    0x2b97e0,
                    &[rt::sx(__t12), __t13 as i64 as u64],
                    &[],
                )
                .0 as u32)
            } as u64)
                .wrapping_shl(26u32)
                | 0x20000u64))
            | 0xc00000000u64)
            | (m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr))) as u64)
                .wrapping_shl(37u32))
            | 0x2000000000000000u64);
        let __t15: u64 = 7u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t9, __t14, __t15)
    };
    {
        let __t16: u32 = this;
        let __t17: u64 = 0x40078u64;
        let __t18: u64 = 77u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t16, __t17, __t18)
    };
    {
        let __t19: u32 = this;
        let __t20: u64 = 0x1310000b0u64;
        let __t21: u64 = 79u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t19, __t20, __t21)
    };
    {
        let __t22: u32 = this;
        let __t23: u64 = 0x30000u64;
        let __t24: u64 = 72u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t22, __t23, __t24)
    };
    {
        let __t25: u32 = this;
        let __t26: u64 = 96u64;
        let __t27: u64 = 21u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t25, __t26, __t27)
    };
    {
        let __t28: u32 = this;
        let __t29: u64 = (((m.r_u32(
            (this.wrapping_add(off!(classSCREFC, mEnv)))
                .wrapping_add(0x10 /* SCREFC_ENV::scissor_b */),
        ))
        .wrapping_sub(1u32) as u64)
            .wrapping_shl(34u32)
            | ((m.r_u32(
                (this.wrapping_add(off!(classSCREFC, mEnv)))
                    .wrapping_add(0xc /* SCREFC_ENV::scissor_t */),
            ) as u64)
                .wrapping_shl(24u32)
                | (((m.r_u32(
                    (this.wrapping_add(off!(classSCREFC, mEnv)))
                        .wrapping_add(0x18 /* SCREFC_ENV::scissor_l */),
                ) as u64)
                    .wrapping_shl(4u32)
                    | 10u64)
                    | ((m.r_u32(
                        (this.wrapping_add(off!(classSCREFC, mEnv)))
                            .wrapping_add(0x14 /* SCREFC_ENV::scissor_r */),
                    ))
                    .wrapping_sub(1u32) as u64)
                        .wrapping_shl(14u32))));
        let __t30: u64 = 9u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t28, __t29, __t30)
    };
    {
        let __t31: u32 = this;
        let __t32: u64 = 0x316u64;
        let __t33: u64 = 0u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t31, __t32, __t33)
    };
    j = 0u32;
    'l0: loop {
        m.step();
        if !(j < 8u32) {
            break;
        }
        {
            let __t34: u32 = this;
            let __t35: u64 = (((j.wrapping_mul(32u32) as u64)
                | ((j.wrapping_mul(32u32)).wrapping_add(31u32) as u64).wrapping_shl(16u32))
                | 0x6f000000000000u64);
            let __t36: u64 = 65u64;
            screen_capture_2bbf60__screfc_pkt_ad(m, __t34, __t35, __t36)
        };
        {
            let __t37: u32 = this;
            let __t38: u64 = 0u64;
            let __t39: u64 = 3u64;
            screen_capture_2bbf60__screfc_pkt_ad(m, __t37, __t38, __t39)
        };
        {
            let __t40: u32 = this;
            let __t41: u64 = 0xffffffff79007000u64;
            let __t42: u64 = 13u64;
            screen_capture_2bbf60__screfc_pkt_ad(m, __t40, __t41, __t42)
        };
        {
            let __t43: u32 = this;
            let __t44: u64 = 0xe002000u64;
            let __t45: u64 = 3u64;
            screen_capture_2bbf60__screfc_pkt_ad(m, __t43, __t44, __t45)
        };
        {
            let __t46: u32 = this;
            let __t47: u64 = 0xffffffff80008000u64;
            let __t48: u64 = 5u64;
            screen_capture_2bbf60__screfc_pkt_ad(m, __t46, __t47, __t48)
        };
        j = j.wrapping_add(1u32);
    }
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 0x100u32) {
            break;
        }
        m.w_u32(
            (fp + 0).wrapping_add(i.wrapping_mul(4)),
            ((i.wrapping_add(i.wrapping_shl(8u32))).wrapping_add(i.wrapping_shl(16u32)))
                .wrapping_add(i.wrapping_shl(24u32)),
        );
        i = i.wrapping_add(1u32);
    }
    {
        let __t49: u32 = this;
        let __t50: u32 = m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr)));
        let __t51: u32 = (fp + 0);
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2b9920,
                &[rt::sx(__t49), rt::sx(__t50), rt::sx(__t51)],
                &[],
            );
        }
    };
    {
        let __t52: u32 = this;
        let __t53: u32 = 0u32;
        let __t54: u32 = 1u32;
        let __t55: u64 = 14u64;
        screen_capture_2bbf60__screfc_pkt_open(m, __t52, __t53, __t54, __t55)
    };
    {
        let __t56: u32 = this;
        let __t57: u64 = 0x131000000u64;
        let __t58: u64 = 79u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t56, __t57, __t58)
    };
    {
        let __t59: u32 = this;
        let __t60: u64 = 0x30000u64;
        let __t61: u64 = 72u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t59, __t60, __t61)
    };
    {
        let __t62: u32 = this;
        let __t63: u64 = 0u64;
        let __t64: u64 = 21u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t62, __t63, __t64)
    };
    {
        let __t65: u32 = this;
        let __t66: u64 = 0xff00000000u64;
        let __t67: u64 = 59u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t65, __t66, __t67)
    };
    {
        let __t68: u32 = this;
        let __t73: u64 = (((((({
            let __t69: u32 = this;
            let __t70: i32 = 0x100i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t69), __t70 as i64 as u64],
                &[],
            )
            .0 as u32)
        } as u64)
            .wrapping_shl(26u32)
            | 0x210f00u64)
            | ({
                let __t71: u32 = this;
                let __t72: i32 = 224i32;
                (super::lcall(
                    m,
                    fp,
                    0x400,
                    0x2b97e0,
                    &[rt::sx(__t71), __t72 as i64 as u64],
                    &[],
                )
                .0 as u32)
            } as u64)
                .wrapping_shl(30u32))
            | 0xc00000000u64)
            | (m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr))) as u64)
                .wrapping_shl(37u32))
            | 0x2000000000000000u64);
        let __t74: u64 = 7u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t68, __t73, __t74)
    };
    {
        let __t75: u32 = this;
        let __t76: u64 = 0x2040088u64;
        let __t77: u64 = 77u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t75, __t76, __t77)
    };
    {
        let __t78: u32 = this;
        let __t79: u64 = 0x6fc003fc005u64;
        let __t80: u64 = 9u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t78, __t79, __t80)
    };
    {
        let __t81: u32 = this;
        let __t82: u64 = 0x316u64;
        let __t83: u64 = 0u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t81, __t82, __t83)
    };
    {
        j_2 = 0u32;
        'l0: loop {
            m.step();
            if !(j_2 < 8u32) {
                break;
            }
            {
                let __t84: u32 = this;
                let __t85: u64 = (((j_2.wrapping_mul(32u32) as u64)
                    | ((j_2.wrapping_mul(32u32)).wrapping_add(31u32) as u64).wrapping_shl(16u32))
                    | 0xff000000000000u64);
                let __t86: u64 = 65u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t84, __t85, __t86)
            };
            {
                let __t87: u32 = this;
                let __t88: u64 = 0x80008u64;
                let __t89: u64 = 3u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t87, __t88, __t89)
            };
            {
                let __t90: u32 = this;
                let __t91: u64 = 0xffffffff79007080u64;
                let __t92: u64 = 13u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t90, __t91, __t92)
            };
            {
                let __t93: u32 = this;
                let __t94: u64 = 0x1c091009u64;
                let __t95: u64 = 3u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t93, __t94, __t95)
            };
            {
                let __t96: u32 = this;
                let __t97: u64 = 0xffffffff95008080u64;
                let __t98: u64 = 5u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t96, __t97, __t98)
            };
            j_2 = j_2.wrapping_add(1u32);
        }
    }
    {
        let __t99: u32 = this;
        let __t100: u64 = 0u64;
        let __t101: u64 = 63u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t99, __t100, __t101)
    };
    {
        let __t102: u32 = this;
        let __t103: u64 = 0xffffff00040038u64;
        let __t104: u64 = 77u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t102, __t103, __t104)
    };
    {
        let __t105: u32 = this;
        let __t110: u64 = (((((({
            let __t106: u32 = this;
            let __t107: i32 = 0x100i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t106), __t107 as i64 as u64],
                &[],
            )
            .0 as u32)
        } as u64)
            .wrapping_shl(26u32)
            | 0x11100u64)
            | ({
                let __t108: u32 = this;
                let __t109: i32 = 112i32;
                (super::lcall(
                    m,
                    fp,
                    0x400,
                    0x2b97e0,
                    &[rt::sx(__t108), __t109 as i64 as u64],
                    &[],
                )
                .0 as u32)
            } as u64)
                .wrapping_shl(30u32))
            | 0xc00000000u64)
            | (m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr))) as u64)
                .wrapping_shl(37u32))
            | 0x2000000000000000u64);
        let __t111: u64 = 7u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t105, __t110, __t111)
    };
    {
        let __t112: u32 = this;
        let __t113: u64 = 0u64;
        let __t114: u64 = 21u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t112, __t113, __t114)
    };
    {
        let __t115: u32 = this;
        let __t116: u64 = 0x316u64;
        let __t117: u64 = 0u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t115, __t116, __t117)
    };
    {
        let __t118: u32 = this;
        let __t119: u64 = 0u64;
        let __t120: u64 = 9u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t118, __t119, __t120)
    };
    {
        j_3 = 0u32;
        'l0: loop {
            m.step();
            if !(j_3 < 4u32) {
                break;
            }
            {
                let __t121: u32 = this;
                let __t122: u64 = (((j_3.wrapping_mul(64u32) as u64)
                    | ((j_3.wrapping_mul(64u32)).wrapping_add(63u32) as u64).wrapping_shl(16u32))
                    | 0x6f000000000000u64);
                let __t123: u64 = 65u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t121, __t122, __t123)
            };
            {
                let __t124: u32 = this;
                let __t125: u64 = 0x80008u64;
                let __t126: u64 = 3u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t124, __t125, __t126)
            };
            {
                let __t127: u32 = this;
                let __t128: u64 = 0x79007000u64;
                let __t129: u64 = 13u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t127, __t128, __t129)
            };
            {
                let __t130: u32 = this;
                let __t131: u64 = 0x7091009u64;
                let __t132: u64 = 3u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t130, __t131, __t132)
            };
            {
                let __t133: u32 = this;
                let __t134: u64 = 0x80008000u64;
                let __t135: u64 = 5u64;
                screen_capture_2bbf60__screfc_pkt_ad(m, __t133, __t134, __t135)
            };
            j_3 = j_3.wrapping_add(1u32);
        }
    }
    {
        let __t136: u32 = this;
        let __t137: u32 = ofs.wrapping_add(56u32);
        let __t138: u32 = 120u32;
        let __t141: u32 = (1i32.wrapping_shl({
            let __t139: u32 = this;
            let __t140: i32 = 0x100i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t139), __t140 as i64 as u64],
                &[],
            )
            .0 as u32)
        }) as u32);
        let __t144: u32 = (1i32.wrapping_shl({
            let __t142: u32 = this;
            let __t143: i32 = 112i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t142), __t143 as i64 as u64],
                &[],
            )
            .0 as u32)
        }) as u32);
        let __t145: u32 = 0u32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bd0e0,
                &[
                    rt::sx(__t136),
                    rt::sx(__t137),
                    rt::sx(__t138),
                    rt::sx(__t141),
                    rt::sx(__t144),
                    rt::sx(__t145),
                ],
                &[],
            );
        }
    };
    {
        let __t146: u32 = this;
        let __t147: u32 = 0u32;
        let __t148: u32 = 1u32;
        let __t149: u64 = 14u64;
        screen_capture_2bbf60__screfc_pkt_open(m, __t146, __t147, __t148, __t149)
    };
    {
        let __t150: u32 = this;
        let __t151: u64 = 0u64;
        let __t152: u64 = 63u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t150, __t151, __t152)
    };
    {
        let __t153: u32 = this;
        let __t154: u32 = (ofs.wrapping_mul(2u32)).wrapping_add(56u32);
        let __t155: u32 = 120u32;
        let __t158: u32 = (1i32.wrapping_shl({
            let __t156: u32 = this;
            let __t157: i32 = 0x100i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t156), __t157 as i64 as u64],
                &[],
            )
            .0 as u32)
        }) as u32);
        let __t161: u32 = (1i32.wrapping_shl({
            let __t159: u32 = this;
            let __t160: i32 = 112i32;
            (super::lcall(
                m,
                fp,
                0x400,
                0x2b97e0,
                &[rt::sx(__t159), __t160 as i64 as u64],
                &[],
            )
            .0 as u32)
        }) as u32);
        let __t162: u32 = 2u32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bd0e0,
                &[
                    rt::sx(__t153),
                    rt::sx(__t154),
                    rt::sx(__t155),
                    rt::sx(__t158),
                    rt::sx(__t161),
                    rt::sx(__t162),
                ],
                &[],
            );
        }
    };
    {
        let __t163: u32 = this;
        let __t164: u32 = 0u32;
        let __t165: u32 = 1u32;
        let __t166: u64 = 14u64;
        screen_capture_2bbf60__screfc_pkt_open(m, __t163, __t164, __t165, __t166)
    };
    {
        let __t167: u32 = this;
        let __t168: u64 = 0u64;
        let __t169: u64 = 63u64;
        screen_capture_2bbf60__screfc_pkt_ad(m, __t167, __t168, __t169)
    };
    m.leave(fp);
}

fn screen_capture_2bbf60__screfc_pkt_open(
    m: &mut Mem<'_>,
    this: u32,
    mut flg: u32,
    mut nreg: u32,
    mut regs: u64,
) {
    let mut qwc: u32 = 0u32;
    let mut nloop: u32 = 0u32;
    let mut p: u32 = 0u32;
    if (((m.r_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0xc /* SCREFC_PACKET::flg */),
    ) == flg)
        && (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(8 /* SCREFC_PACKET::nreg */),
        ) == nreg))
        && (m.r_u64(
            this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
        ) == regs))
    {
        return;
    }
    if (m.r_u64(
        this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
    ) != 0)
    {
        qwc = ((rt::div_s32(
            ((m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
            ))
            .wrapping_sub(
                m.r_u32(
                    (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                        .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
                ),
            ) as i32
                / 1),
            16i32,
        ))
        .wrapping_sub(1i32) as u32);
        if (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0xc /* SCREFC_PACKET::flg */),
        ) == 1u32)
        {
            qwc = qwc.wrapping_mul(2u32);
        }
        nloop = (if (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(8 /* SCREFC_PACKET::nreg */),
        ) != 0)
        {
            rt::div_u32(
                qwc,
                m.r_u32(
                    (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                        .wrapping_add(8 /* SCREFC_PACKET::nreg */),
                ),
            )
        } else {
            rt::div_u32(qwc, 16u32)
        });
        if (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0xc /* SCREFC_PACKET::flg */),
        ) == 2u32)
        {
            nloop = qwc;
        }
        {
            let __a = m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
            );
            let __v = (((m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0xc /* SCREFC_PACKET::flg */),
            ) as u64)
                .wrapping_shl(58u32)
                | (nloop as u64))
                | (m.r_u32(
                    (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                        .wrapping_add(8 /* SCREFC_PACKET::nreg */),
                ) as u64)
                    .wrapping_shl(60u32));
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
            ))
            .wrapping_add(8);
            let __v = m.r_u64(
                this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
            );
            m.w_u64(__a, __v);
        }
        m.w_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0xc /* SCREFC_PACKET::flg */),
            0u32,
        );
        m.w_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(8 /* SCREFC_PACKET::nreg */),
            0u32,
        );
        m.w_u64(
            this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
            0u64,
        );
    }
    p = m.r_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
        p.wrapping_add(0x10),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
        p,
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0xc /* SCREFC_PACKET::flg */),
        flg,
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(8 /* SCREFC_PACKET::nreg */),
        nreg,
    );
    m.w_u64(
        this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
        regs,
    );
}

fn screen_capture_2bbf60__screfc_pkt_ad(m: &mut Mem<'_>, this: u32, mut data: u64, mut reg: u64) {
    {
        let __a = m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
        );
        let __v = data;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
        ))
        .wrapping_add(8);
        let __v = reg;
        m.w_u64(__a, __v);
    }
    {
        let __t1 = (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PACKET::pCur */);
        {
            let __a = __t1;
            let __v = (m.r_u32(__t1)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
}

pub(super) fn run_2bbf60(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        screen_capture_2bbf60_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSCREFC, mClut_adr) == 0x78d0);
    assert!(core::mem::offset_of!(sor_types::classSCREFC, mEnv) == 0x78b4);
};

/// `classSCREFC::rgb_to_alpha` at `0x2bd0e0` (2704 bytes), from `c_screfc/2bd0e0_rgb_to_alpha.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn rgb_to_alpha_2bd0e0(
    g: &mut dyn Guest,
    this: u32,
    fadr_dst: u32,
    fadr_src: u32,
    dw: u32,
    dh: u32,
    rgb_mode: u32,
) {
    let mut m = Mem::new(g);
    rgb_to_alpha_2bd0e0_body(&mut m, this, fadr_dst, fadr_src, dw, dh, rgb_mode)
}

fn rgb_to_alpha_2bd0e0_body(
    m: &mut Mem<'_>,
    this: u32,
    mut fadr_dst: u32,
    mut fadr_src: u32,
    mut dw: u32,
    mut dh: u32,
    mut rgb_mode: u32,
) {
    let mut j: u32 = 0u32;
    let mut ofs: u32 = 0u32;
    let mut bx: u32 = 0u32;
    if (rgb_mode == 1u32) {
        {
            let __t1: u32 = this;
            let __t2: u32 = 0u32;
            let __t3: u32 = 1u32;
            let __t4: u64 = 14u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_open(m, __t1, __t2, __t3, __t4)
        };
        {
            let __t5: u32 = this;
            let __t6: u64 = 0x1310000b0u64;
            let __t7: u64 = 79u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t5, __t6, __t7)
        };
        {
            let __t8: u32 = this;
            let __t9: u64 = 0x30000u64;
            let __t10: u64 = 72u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t8, __t9, __t10)
        };
        {
            let __t11: u32 = this;
            let __t12: u64 = 0u64;
            let __t13: u64 = 21u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t11, __t12, __t13)
        };
        {
            let __t14: u32 = this;
            let __t15: u64 = 0xff00000000u64;
            let __t16: u64 = 59u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t14, __t15, __t16)
        };
        {
            let __t17: u32 = this;
            let __t18: u64 = (((dw.wrapping_sub(1u32) as u64).wrapping_shl(14u32) | 10u64)
                | (dh.wrapping_shl(1u32) as u64).wrapping_shl(34u32));
            let __t19: u64 = 9u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t17, __t18, __t19)
        };
        {
            let __t20: u32 = this;
            let __t25: u64 = (((((({
                let __t21: u32 = this;
                let __t22: i32 = (dw as i32);
                (m.call(0x2b97e0, &[rt::sx(__t21), __t22 as i64 as u64], &[])
                    .0 as u32)
            } as u64)
                .wrapping_shl(26u32)
                | (((dw.wrapping_shr(6u32) as u64).wrapping_shl(14u32)
                    | (fadr_src.wrapping_shl(5u32) as u64))
                    | 0x200000u64))
                | ({
                    let __t23: u32 = this;
                    let __t24: i32 = (dh.wrapping_shl(1u32) as i32);
                    (m.call(0x2b97e0, &[rt::sx(__t23), __t24 as i64 as u64], &[])
                        .0 as u32)
                } as u64)
                    .wrapping_shl(30u32))
                | 0xc00000000u64)
                | (m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr))) as u64)
                    .wrapping_shl(37u32))
                | 0x2000000000000000u64);
            let __t26: u64 = 7u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t20, __t25, __t26)
        };
        {
            let __t27: u32 = this;
            let __t28: u64 = (((fadr_dst as u64)
                | (dw.wrapping_shr(6u32) as u64).wrapping_shl(16u32))
                | 0x2000000u64);
            let __t29: u64 = 77u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t27, __t28, __t29)
        };
        {
            let __t30: u32 = this;
            let __t31: u64 = 0x316u64;
            let __t32: u64 = 0u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t30, __t31, __t32)
        };
        j = 0u32;
        'l0: loop {
            m.step();
            if !(j
                < (m.r_u32(
                    (this.wrapping_add(off!(classSCREFC, mEnv)))
                        .wrapping_add(0x14 /* SCREFC_ENV::scissor_r */),
                ))
                .wrapping_shr(5u32))
            {
                break;
            }
            {
                let __t33: u32 = this;
                let __t34: u64 = (((j.wrapping_mul(32u32) as u64)
                    | ((j.wrapping_mul(32u32)).wrapping_add(31u32) as u64).wrapping_shl(16u32))
                    | ((dh.wrapping_shl(1u32)).wrapping_sub(1u32) as u64).wrapping_shl(48u32));
                let __t35: u64 = 65u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t33, __t34, __t35)
            };
            {
                let __t36: u32 = this;
                let __t37: u64 = 0x80008u64;
                let __t38: u64 = 3u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t36, __t37, __t38)
            };
            {
                let __t39: u32 = this;
                let __t40: u64 = 0xffffffff79007080u64;
                let __t41: u64 = 13u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t39, __t40, __t41)
            };
            {
                let __t42: u32 = this;
                let __t43: u64 = (((dw.wrapping_mul(16u32)).wrapping_add(9u32) as u64)
                    | (((dh.wrapping_shl(1u32)).wrapping_mul(16u32)).wrapping_add(9u32) as u64)
                        .wrapping_shl(16u32));
                let __t44: u64 = 3u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t42, __t43, __t44)
            };
            {
                let __t45: u32 = this;
                let __t46: u64 = ((((dw.wrapping_add(0x708u32)).wrapping_mul(16u32) as u64)
                    | (((dh.wrapping_shl(1u32)).wrapping_add(0x790u32)).wrapping_mul(16u32)
                        as u64)
                        .wrapping_shl(16u32))
                    | 0xffffffff00000000u64);
                let __t47: u64 = 5u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t45, __t46, __t47)
            };
            j = j.wrapping_add(1u32);
        }
        {
            let __t48: u32 = this;
            let __t49: u64 = 0u64;
            let __t50: u64 = 63u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t48, __t49, __t50)
        };
    } else {
        ofs = 0u32;
        if (rgb_mode == 2u32) {
            ofs = 8u32;
        }
        {
            let __t51: u32 = this;
            let __t52: u32 = 0u32;
            let __t53: u32 = 1u32;
            let __t54: u64 = 14u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_open(m, __t51, __t52, __t53, __t54)
        };
        {
            let __t55: u32 = this;
            let __t56: u64 = 0x1310000b0u64;
            let __t57: u64 = 79u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t55, __t56, __t57)
        };
        {
            let __t58: u32 = this;
            let __t59: u64 = 0x30000u64;
            let __t60: u64 = 72u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t58, __t59, __t60)
        };
        {
            let __t61: u32 = this;
            let __t62: u64 = (((fadr_dst as u64)
                | (dw.wrapping_shr(6u32) as u64).wrapping_shl(16u32))
                | 0xffffff00000000u64);
            let __t63: u64 = 77u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t61, __t62, __t63)
        };
        {
            let __t64: u32 = this;
            let __t69: u64 = (((((({
                let __t65: u32 = this;
                let __t66: i32 = (dw.wrapping_mul(2u32) as i32);
                (m.call(0x2b97e0, &[rt::sx(__t65), __t66 as i64 as u64], &[])
                    .0 as u32)
            } as u64)
                .wrapping_shl(26u32)
                | (((fadr_src.wrapping_shl(5u32) as u64)
                    | ((dw.wrapping_mul(2u32)).wrapping_shr(6u32) as u64)
                        .wrapping_shl(14u32))
                    | 0x1300000u64))
                | ({
                    let __t67: u32 = this;
                    let __t68: i32 = (dh.wrapping_mul(2u32) as i32);
                    (m.call(0x2b97e0, &[rt::sx(__t67), __t68 as i64 as u64], &[])
                        .0 as u32)
                } as u64)
                    .wrapping_shl(30u32))
                | 0xc00000000u64)
                | (m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr))) as u64)
                    .wrapping_shl(37u32))
                | 0x2000000000000000u64);
            let __t70: u64 = 7u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t64, __t69, __t70)
        };
        {
            let __t71: u32 = this;
            let __t72: u64 = 0u64;
            let __t73: u64 = 21u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t71, __t72, __t73)
        };
        {
            let __t74: u32 = this;
            let __t75: u64 = 0x316u64;
            let __t76: u64 = 0u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t74, __t75, __t76)
        };
        {
            let __t77: u32 = this;
            let __t78: u64 = ((dw.wrapping_sub(1u32) as u64).wrapping_shl(16u32)
                | (dh.wrapping_sub(1u32) as u64).wrapping_shl(48u32));
            let __t79: u64 = 65u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t77, __t78, __t79)
        };
        {
            let __t80: u32 = this;
            let __t81: u64 = ((ofs as u64).wrapping_shl(14u32) | 0x3fd003f7fu64);
            let __t82: u64 = 9u64;
            rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t80, __t81, __t82)
        };
        bx = 0u32;
        'l0: loop {
            m.step();
            if !(bx < (dw.wrapping_mul(dh)).wrapping_shr(11u32)) {
                break;
            }
            {
                let __t83: u32 = this;
                let __t84: u32 = 0u32;
                let __t85: u32 = 1u32;
                let __t86: u64 = 14u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_open(m, __t83, __t84, __t85, __t86)
            };
            {
                let __t87: u32 = this;
                let __t88: u64 = 0u64;
                let __t89: u64 = 63u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t87, __t88, __t89)
            };
            {
                let __t90: u32 = this;
                let __t91: u64 = (((dw.wrapping_shr(6u32) as u64).wrapping_shl(16u32)
                    | (fadr_dst.wrapping_add(bx) as u64))
                    | 0xffffff00000000u64);
                let __t92: u64 = 77u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t90, __t91, __t92)
            };
            {
                let __t93: u32 = this;
                let __t98: u64 = (((((({
                    let __t94: u32 = this;
                    let __t95: i32 = (dw.wrapping_mul(2u32) as i32);
                    (m.call(0x2b97e0, &[rt::sx(__t94), __t95 as i64 as u64], &[])
                        .0 as u32)
                } as u64)
                    .wrapping_shl(26u32)
                    | ((((dw.wrapping_mul(2u32)).wrapping_shr(6u32) as u64)
                        .wrapping_shl(14u32)
                        | ((fadr_src.wrapping_add(bx)).wrapping_shl(5u32) as u64))
                        | 0x1300000u64))
                    | ({
                        let __t96: u32 = this;
                        let __t97: i32 = (dh.wrapping_mul(2u32) as i32);
                        (m.call(0x2b97e0, &[rt::sx(__t96), __t97 as i64 as u64], &[])
                            .0 as u32)
                    } as u64)
                        .wrapping_shl(30u32))
                    | 0xc00000000u64)
                    | (m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr))) as u64)
                        .wrapping_shl(37u32))
                    | 0x2000000000000000u64);
                let __t99: u64 = 7u64;
                rgb_to_alpha_2bd0e0__screfc_pkt_ad(m, __t93, __t98, __t99)
            };
            {
                let __t100: u32 = this;
                let __t101: i32 = 3i32;
                {
                    let _ = m.call(0x2e29b0, &[rt::sx(__t100), __t101 as i64 as u64], &[]);
                }
            };
            bx = bx.wrapping_add(1u32);
        }
    }
}

fn rgb_to_alpha_2bd0e0__screfc_pkt_open(
    m: &mut Mem<'_>,
    this: u32,
    mut flg: u32,
    mut nreg: u32,
    mut regs: u64,
) {
    let mut qwc: u32 = 0u32;
    let mut nloop: u32 = 0u32;
    let mut p: u32 = 0u32;
    if (((m.r_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0xc /* SCREFC_PACKET::flg */),
    ) == flg)
        && (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(8 /* SCREFC_PACKET::nreg */),
        ) == nreg))
        && (m.r_u64(
            this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
        ) == regs))
    {
        return;
    }
    if (m.r_u64(
        this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
    ) != 0)
    {
        qwc = ((rt::div_s32(
            ((m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
            ))
            .wrapping_sub(
                m.r_u32(
                    (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                        .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
                ),
            ) as i32
                / 1),
            16i32,
        ))
        .wrapping_sub(1i32) as u32);
        if (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0xc /* SCREFC_PACKET::flg */),
        ) == 1u32)
        {
            qwc = qwc.wrapping_mul(2u32);
        }
        nloop = (if (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(8 /* SCREFC_PACKET::nreg */),
        ) != 0)
        {
            rt::div_u32(
                qwc,
                m.r_u32(
                    (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                        .wrapping_add(8 /* SCREFC_PACKET::nreg */),
                ),
            )
        } else {
            rt::div_u32(qwc, 16u32)
        });
        if (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0xc /* SCREFC_PACKET::flg */),
        ) == 2u32)
        {
            nloop = qwc;
        }
        {
            let __a = m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
            );
            let __v = (((m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0xc /* SCREFC_PACKET::flg */),
            ) as u64)
                .wrapping_shl(58u32)
                | (nloop as u64))
                | (m.r_u32(
                    (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                        .wrapping_add(8 /* SCREFC_PACKET::nreg */),
                ) as u64)
                    .wrapping_shl(60u32));
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
            ))
            .wrapping_add(8);
            let __v = m.r_u64(
                this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
            );
            m.w_u64(__a, __v);
        }
        m.w_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0xc /* SCREFC_PACKET::flg */),
            0u32,
        );
        m.w_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(8 /* SCREFC_PACKET::nreg */),
            0u32,
        );
        m.w_u64(
            this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
            0u64,
        );
    }
    p = m.r_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
        p.wrapping_add(0x10),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x10 /* SCREFC_PACKET::pTag */),
        p,
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0xc /* SCREFC_PACKET::flg */),
        flg,
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(8 /* SCREFC_PACKET::nreg */),
        nreg,
    );
    m.w_u64(
        this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PACKET::regs */
        regs,
    );
}

fn rgb_to_alpha_2bd0e0__screfc_pkt_ad(m: &mut Mem<'_>, this: u32, mut data: u64, mut reg: u64) {
    {
        let __a = m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
        );
        let __v = data;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x1c /* SCREFC_PACKET::pCur */),
        ))
        .wrapping_add(8);
        let __v = reg;
        m.w_u64(__a, __v);
    }
    {
        let __t1 = (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PACKET::pCur */);
        {
            let __a = __t1;
            let __v = (m.r_u32(__t1)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
}

pub(super) fn run_2bd0e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        rgb_to_alpha_2bd0e0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
            rt_arg(int, 4) as u32,
            rt_arg(int, 5) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSCREFC, mClut_adr) == 0x78d0);
    assert!(core::mem::offset_of!(sor_types::classSCREFC, mEnv) == 0x78b4);
};

/// `classSCREFC::screfc_gamma_correct` at `0x2bdb70` (864 bytes), from `c_screfc/2bdb70_screfc_gamma_correct.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - float to unsigned int conversion (sequence unverified)
/// - unsigned int to float conversion (sequence unverified)
pub fn screfc_gamma_correct_2bdb70(g: &mut dyn Guest, this: u32, pWk: u32) {
    let mut m = Mem::new(g);
    screfc_gamma_correct_2bdb70_body(&mut m, this, pWk)
}

fn screfc_gamma_correct_2bdb70_body(m: &mut Mem<'_>, this: u32, mut pWk: u32) {
    let fp = m.enter(0x400);
    let mut i: u32 = 0u32;
    let mut fi: Ps2F32 = Ps2F32::ZERO;
    let mut r: u32 = 0u32;
    let mut g_: u32 = 0u32;
    let mut b: u32 = 0u32;
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 0x100u32) {
            break;
        }
        fi = (rt::f32_from_u32(i) / Ps2F32::from_bits(0x437f0000)/* 255.0 */);
        r = ((m.r_u32(pWk.wrapping_add(off!(SCREFC_GAMMA_CORRECT, base))) & 255u32).wrapping_mul(((Ps2F32::from_bits(0x437f0000) /* 255.0 */ * {
            let __t1: Ps2F32 = fi;
            let __t2: Ps2F32 = (Ps2F32::from_bits(0x3f800000) /* 1.0 */ / m.r_f32(pWk.wrapping_add(off!(SCREFC_GAMMA_CORRECT, r))));
            super::lcall(m, fp, 0x400, 0x11f870, &[], &[__t1, __t2]).1
        }).to_i32() as u32))).wrapping_shr(7u32);
        g_ = (((m.r_u32(pWk.wrapping_add(off!(SCREFC_GAMMA_CORRECT, base)))).wrapping_shr(8u32) & 255u32).wrapping_mul(((Ps2F32::from_bits(0x437f0000) /* 255.0 */ * {
            let __t3: Ps2F32 = fi;
            let __t4: Ps2F32 = (Ps2F32::from_bits(0x3f800000) /* 1.0 */ / m.r_f32(pWk.wrapping_add(off!(SCREFC_GAMMA_CORRECT, g))));
            super::lcall(m, fp, 0x400, 0x11f870, &[], &[__t3, __t4]).1
        }).to_i32() as u32))).wrapping_shr(7u32);
        b = (((m.r_u32(pWk.wrapping_add(off!(SCREFC_GAMMA_CORRECT, base)))).wrapping_shr(16u32) & 255u32).wrapping_mul(((Ps2F32::from_bits(0x437f0000) /* 255.0 */ * {
            let __t5: Ps2F32 = fi;
            let __t6: Ps2F32 = (Ps2F32::from_bits(0x3f800000) /* 1.0 */ / m.r_f32(pWk.wrapping_add(off!(SCREFC_GAMMA_CORRECT, b))));
            super::lcall(m, fp, 0x400, 0x11f870, &[], &[__t5, __t6]).1
        }).to_i32() as u32))).wrapping_shr(7u32);
        if (r > 255u32) {
            r = 255u32;
        }
        if (g_ > 255u32) {
            g_ = 255u32;
        }
        if (b > 255u32) {
            b = 255u32;
        }
        m.w_u32(
            (fp + 0).wrapping_add(i.wrapping_mul(4)),
            ((r.wrapping_add(g_.wrapping_shl(8u32))).wrapping_add(b.wrapping_shl(16u32)))
                .wrapping_add(i.wrapping_shl(24u32)),
        );
        i = i.wrapping_add(1u32);
    }
    {
        let __t7: u32 = this;
        let __t8: u32 = 120u32;
        let __t9: u32 = 0u32;
        let __t10: u32 = 0x200u32;
        let __t11: u32 = 224u32;
        let __t12: u32 = 1u32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bd0e0,
                &[
                    rt::sx(__t7),
                    rt::sx(__t8),
                    rt::sx(__t9),
                    rt::sx(__t10),
                    rt::sx(__t11),
                    rt::sx(__t12),
                ],
                &[],
            );
        }
    };
    {
        let __t13: u32 = this;
        let __t14: u32 = m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr)));
        let __t15: u32 = (fp + 0);
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2b9920,
                &[rt::sx(__t13), rt::sx(__t14), rt::sx(__t15)],
                &[],
            );
        }
    };
    {
        let __t16: u32 = this;
        let __t17: u32 = 0u32;
        let __t18: u32 = 120u32;
        let __t19: u32 = 0x200u32;
        let __t20: u32 = 224u32;
        let __t21: u32 = m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr)));
        let __t22: u32 = 0xffff00ffu32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bba90,
                &[
                    rt::sx(__t16),
                    rt::sx(__t17),
                    rt::sx(__t18),
                    rt::sx(__t19),
                    rt::sx(__t20),
                    rt::sx(__t21),
                    rt::sx(__t22),
                ],
                &[],
            );
        }
    };
    {
        let __t23: u32 = this;
        let __t24: u32 = 120u32;
        let __t25: u32 = 0u32;
        let __t26: u32 = 0x200u32;
        let __t27: u32 = 224u32;
        let __t28: u32 = 0u32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bd0e0,
                &[
                    rt::sx(__t23),
                    rt::sx(__t24),
                    rt::sx(__t25),
                    rt::sx(__t26),
                    rt::sx(__t27),
                    rt::sx(__t28),
                ],
                &[],
            );
        }
    };
    {
        let __t29: u32 = this;
        let __t30: u32 = m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr)));
        let __t31: u32 = (fp + 0);
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2b9920,
                &[rt::sx(__t29), rt::sx(__t30), rt::sx(__t31)],
                &[],
            );
        }
    };
    {
        let __t32: u32 = this;
        let __t33: u32 = 0u32;
        let __t34: u32 = 120u32;
        let __t35: u32 = 0x200u32;
        let __t36: u32 = 224u32;
        let __t37: u32 = m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr)));
        let __t38: u32 = 0xffffff00u32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bba90,
                &[
                    rt::sx(__t32),
                    rt::sx(__t33),
                    rt::sx(__t34),
                    rt::sx(__t35),
                    rt::sx(__t36),
                    rt::sx(__t37),
                    rt::sx(__t38),
                ],
                &[],
            );
        }
    };
    {
        let __t39: u32 = this;
        let __t40: u32 = 120u32;
        let __t41: u32 = 0u32;
        let __t42: u32 = 0x200u32;
        let __t43: u32 = 224u32;
        let __t44: u32 = 2u32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bd0e0,
                &[
                    rt::sx(__t39),
                    rt::sx(__t40),
                    rt::sx(__t41),
                    rt::sx(__t42),
                    rt::sx(__t43),
                    rt::sx(__t44),
                ],
                &[],
            );
        }
    };
    {
        let __t45: u32 = this;
        let __t46: u32 = m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr)));
        let __t47: u32 = (fp + 0);
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2b9920,
                &[rt::sx(__t45), rt::sx(__t46), rt::sx(__t47)],
                &[],
            );
        }
    };
    {
        let __t48: u32 = this;
        let __t49: u32 = 0u32;
        let __t50: u32 = 120u32;
        let __t51: u32 = 0x200u32;
        let __t52: u32 = 224u32;
        let __t53: u32 = m.r_u32(this.wrapping_add(off!(classSCREFC, mClut_adr)));
        let __t54: u32 = 0xff00ffffu32;
        {
            let _ = super::lcall(
                m,
                fp,
                0x400,
                0x2bba90,
                &[
                    rt::sx(__t48),
                    rt::sx(__t49),
                    rt::sx(__t50),
                    rt::sx(__t51),
                    rt::sx(__t52),
                    rt::sx(__t53),
                    rt::sx(__t54),
                ],
                &[],
            );
        }
    };
    m.leave(fp);
}

pub(super) fn run_2bdb70(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        screfc_gamma_correct_2bdb70_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SCREFC_GAMMA_CORRECT, b) == 0x18);
    assert!(core::mem::offset_of!(sor_types::SCREFC_GAMMA_CORRECT, base) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::SCREFC_GAMMA_CORRECT, g) == 0x14);
    assert!(core::mem::offset_of!(sor_types::SCREFC_GAMMA_CORRECT, r) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classSCREFC, mClut_adr) == 0x78d0);
};

/// `classSCREFC::call_module` at `0x2e29b0` (296 bytes), from `c_screfc/2e29b0_call_module.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn call_module_2e29b0(g: &mut dyn Guest, this: u32, id: u8) {
    let mut m = Mem::new(g);
    call_module_2e29b0_body(&mut m, this, id)
}

fn call_module_2e29b0_body(m: &mut Mem<'_>, this: u32, mut id: u8) {
    if (!(m.r_u32(
        (this.wrapping_add(0x7808 /* classSCREFC::mpModule */))
            .wrapping_add((id as u32).wrapping_mul(4)),
    ) != 0)
        || !({
            let __a = (m.r_u32(
                (this.wrapping_add(0x7808 /* classSCREFC::mpModule */))
                    .wrapping_add((id as u32).wrapping_mul(4)),
            )/* SCREFC_MODULE::mValid */)
            .wrapping_add(
                (m.r_i32(this.wrapping_add(0x7848 /* classSCREFC::mBuff_no */)) as u32)
                    .wrapping_mul(4),
            );
            m.r_i32(__a)
        } != 0))
    {
        if !({
            let __t1: u32 = this;
            let __t2: u32 = m.r_u32(
                (this.wrapping_add(0x7808 /* classSCREFC::mpModule */))
                    .wrapping_add((id as u32).wrapping_mul(4)),
            );
            (m.call(0x2e30e0, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u8)
        } != 0)
        {
            return;
        }
        's0: {
            match (id as i32) {
                0i32 => {
                    {
                        let __t3: u32 = this;
                        {
                            let _ = m.call(0x2ba790, &[rt::sx(__t3)], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t4: u32 = this;
                        {
                            let _ = m.call(0x2b9f10, &[rt::sx(__t4)], &[]);
                        }
                    };
                }
                2i32 => {
                    {
                        let __t5: u32 = this;
                        {
                            let _ = m.call(0x2bbf60, &[rt::sx(__t5)], &[]);
                        }
                    };
                }
                3i32 => {
                    {
                        let __t6: u32 = this;
                        {
                            let _ = m.call(0x2bcdb0, &[rt::sx(__t6)], &[]);
                        }
                    };
                }
                4i32 => {
                    {
                        let __t7: u32 = this;
                        let __t8: u32 = 0u32;
                        let __t9: u32 = 0x200u32;
                        let __t10: u32 = 224u32;
                        {
                            let _ = m.call(
                                0x2b87c0,
                                &[rt::sx(__t7), rt::sx(__t8), rt::sx(__t9), rt::sx(__t10)],
                                &[],
                            );
                        }
                    };
                }
                _ => {}
            }
        }
        {
            let __a = (this.wrapping_add(0x7808 /* classSCREFC::mpModule */))
                .wrapping_add((id as u32).wrapping_mul(4));
            let __v = {
                let __t11: u32 = this;
                (m.call(0x2e2cb0, &[rt::sx(__t11)], &[]).0 as u32)
            };
            m.w_u32(__a, __v);
        }
    }
    {
        let __t12: u32 = this;
        let __t13: u32 = m.r_u32(
            (this.wrapping_add(0x7808 /* classSCREFC::mpModule */))
                .wrapping_add((id as u32).wrapping_mul(4)),
        );
        {
            let _ = m.call(0x2e2ae0, &[rt::sx(__t12), rt::sx(__t13)], &[]);
        }
    };
}

pub(super) fn run_2e29b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        call_module_2e29b0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classSCREFC::begin_module` at `0x2e30e0` (340 bytes), from `c_screfc/2e30e0_begin_module.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn begin_module_2e30e0(g: &mut dyn Guest, this: u32, pMod: u32) -> u8 {
    let mut m = Mem::new(g);
    begin_module_2e30e0_body(&mut m, this, pMod)
}

fn begin_module_2e30e0_body(m: &mut Mem<'_>, this: u32, mut pMod: u32) -> u8 {
    let mut i: u32 = 0u32;
    let mut pTmp: u32 = 0u32;
    let mut p: u32 = 0u32;
    {
        let (__d, __s) = (
            (this.wrapping_add(0x7850 /* classSCREFC::mStack */)).wrapping_add(
                ({
                    let __t1 = this.wrapping_add(0x78b0 /* classSCREFC::mStack_num */);
                    let __t2: u32 = m.r_u32(__t1);
                    {
                        let __a = __t1;
                        let __v = (m.r_u32(__t1)).wrapping_add(1u32);
                        m.w_u32(__a, __v);
                    }
                    __t2
                })
                .wrapping_mul(0x30),
            ),
            this.wrapping_add(0x7820 /* classSCREFC::pkt */),
        );
        m.copy(__d, __s, 0x2c);
    }
    if ((pMod as u32) == 0u32) {
        i = 0u32;
        'l0: loop {
            m.step();
            if !(i < 21u32) {
                break;
            }
            pTmp =
                (this.wrapping_add(off!(classSCREFC, mModule))).wrapping_add(i.wrapping_mul(0x400));
            if ((((pTmp as u32)
                != (m.r_u32(
                    (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                        .wrapping_add(0x20 /* SCREFC_PKT_STATE::pModule */),
                ) as u32))
                && ((m.r_u32(pTmp.wrapping_add(off!(SCREFC_MODULE, pData))) as u32) == 0u32))
                && ((m.r_u32((pTmp.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(4))
                    as u32)
                    == 0u32))
            {
                pMod = pTmp;
                break 'l0;
            }
            i = i.wrapping_add(1u32);
        }
        if ((pMod as u32) == 0u32) {
            let _ = {
                let __t3: u32 = 0x4a0720u32;
                (m.call(0x126f60, &[rt::sx(__t3)], &[]).0 as i32)
            };
            return 0u8;
        }
    }
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x20 /* SCREFC_PKT_STATE::pModule */),
        pMod,
    );
    {
        let __a = (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x20 /* SCREFC_PKT_STATE::pModule */),
        ))
        .wrapping_add(off!(SCREFC_MODULE, pBase));
        let __v = m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
        );
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x20 /* SCREFC_PKT_STATE::pModule */),
        ))
        .wrapping_add(off!(SCREFC_MODULE, mark_pt));
        let __v = 0u16;
        m.w_u16(__a, __v);
    }
    {
        let __a = (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */);
        let __v = {
            let __a = (m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x20 /* SCREFC_PKT_STATE::pModule */),
            ))
            .wrapping_add(off!(SCREFC_MODULE, pBase));
            m.r_u32(__a)
        };
        m.w_u32(__a, __v);
    }
    p = m.r_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
        p.wrapping_add(0x10),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x14 /* SCREFC_PKT_STATE::pTop */),
        p,
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x10 /* SCREFC_PKT_STATE::pTag */),
        0x0u32,
    );
    m.w_u64(
        this.wrapping_add(0x7820 /* classSCREFC::pkt */), /* SCREFC_PKT_STATE::regs */
        0u64,
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(8 /* SCREFC_PKT_STATE::nreg */),
        0u32,
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0xc /* SCREFC_PKT_STATE::flg */),
        0u32,
    );
    return 1u8;
}

pub(super) fn run_2e30e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        begin_module_2e30e0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as u64,
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SCREFC_MODULE, mark_pt) == 0xe);
    assert!(core::mem::offset_of!(sor_types::SCREFC_MODULE, pBase) == 0x8);
    assert!(core::mem::offset_of!(sor_types::SCREFC_MODULE, pData) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSCREFC, mModule) == 0x2000);
};

/// `classSCREFC::apply_effect` at `0x2e4960` (1808 bytes), from `c_screfc/2e4960_apply_effect.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn apply_effect_2e4960(g: &mut dyn Guest, this: u32, pWk: u32) -> u32 {
    let mut m = Mem::new(g);
    apply_effect_2e4960_body(&mut m, this, pWk)
}

fn apply_effect_2e4960_body(m: &mut Mem<'_>, this: u32, mut pWk: u32) -> u32 {
    let mut p: u32 = 0u32;
    let mut hash: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut pM: u32 = 0u32;
    let mut d: u32 = 0u32;
    if (((m.r_u16(pWk.wrapping_add(4 /* SCREFC_WORK::attr */)) as i32) & 32i32) != 0) {
        if (m.r_u8(this.wrapping_add(0x7846 /* classSCREFC::mPre_once */)) != 0) {
            if !(m.r_u8(this.wrapping_add(0x7844 /* classSCREFC::mPre_done */)) != 0) {
                m.w_u8(this.wrapping_add(0x7844 /* classSCREFC::mPre_done */), 1u8);
                {
                    let __t1: u32 = this;
                    let __t2: i32 = 1i32;
                    {
                        let _ = m.call(0x2e29b0, &[rt::sx(__t1), __t2 as i64 as u64], &[]);
                    }
                };
            }
        } else {
            {
                let __t3: u32 = this;
                let __t4: i32 = 0i32;
                {
                    let _ = m.call(0x2e29b0, &[rt::sx(__t3), __t4 as i64 as u64], &[]);
                }
            };
        }
    }
    p = pWk.wrapping_add(0x10 /* SCREFC_WORK::data */);
    hash = 0u32;
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < (m.r_u16(pWk.wrapping_add(6 /* SCREFC_WORK::data_size */)) as u32)) {
            break;
        }
        d = m.r_u32(p.wrapping_add(i.wrapping_mul(4)));
        hash = hash.wrapping_add(
            (d.wrapping_shr((i & 31u32)) | d.wrapping_shl(32u32.wrapping_sub((i & 31u32)))),
        );
        i = i.wrapping_add(1u32);
    }
    if (m.r_u32(pWk.wrapping_add(8 /* SCREFC_WORK::hashcode */)) != hash) {
        pM = m.r_u32(pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */));
        {
            let __t5: u32 = this;
            let __t6: u32 = pM;
            apply_effect_2e4960__screfc_free_module(m, __t5, __t6)
        };
        m.w_u32(pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */), 0x0u32);
        m.w_u32(pWk.wrapping_add(8 /* SCREFC_WORK::hashcode */), hash);
    }
    pM = m.r_u32(pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */));
    if (((pM as u32) == 0u32)
        || (((pM as u32) != 0u32)
            && (({
                let __a = (pM.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(
                    (m.r_u32(this.wrapping_add(0x7848 /* classSCREFC::mFrame */))).wrapping_mul(4),
                );
                m.r_u32(__a)
            } as u32)
                == 0u32)))
    {
        if !(((m.r_u16(pWk.wrapping_add(4 /* SCREFC_WORK::attr */)) as i32) & 0x1000i32) != 0) {
            let _ = {
                let __t7: u32 = this;
                let __t8: u32 = pM;
                (m.call(0x2e30e0, &[rt::sx(__t7), rt::sx(__t8)], &[]).0 as u8)
            };
        }
        's0: {
            match (m.r_u8(pWk /* SCREFC_WORK::id */) as i32) {
                0i32 => {}
                1i32 => {
                    {
                        let __t9: u32 = this;
                        let __t10: u32 = pWk;
                        {
                            let _ = m.call(0x2e2640, &[rt::sx(__t9), rt::sx(__t10)], &[]);
                        }
                    };
                }
                2i32 => {
                    {
                        let __t11: u32 = this;
                        let __t12: u32 = pWk;
                        {
                            let _ = m.call(0x2cb400, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                        }
                    };
                }
                3i32 => {
                    {
                        let __t13: u32 = this;
                        let __t14: u32 = pWk;
                        {
                            let _ = m.call(0x2d0620, &[rt::sx(__t13), rt::sx(__t14)], &[]);
                        }
                    };
                }
                4i32 => {
                    {
                        let __t15: u32 = this;
                        let __t16: u32 = pWk;
                        {
                            let _ = m.call(0x2c1870, &[rt::sx(__t15), rt::sx(__t16)], &[]);
                        }
                    };
                }
                5i32 => {
                    {
                        let __t17: u32 = this;
                        let __t18: u32 = pWk;
                        {
                            let _ = m.call(0x2c04c0, &[rt::sx(__t17), rt::sx(__t18)], &[]);
                        }
                    };
                }
                6i32 => {
                    {
                        let __t19: u32 = this;
                        let __t20: u32 = pWk;
                        {
                            let _ = m.call(0x2d0a00, &[rt::sx(__t19), rt::sx(__t20)], &[]);
                        }
                    };
                }
                7i32 => {
                    {
                        let __t21: u32 = this;
                        let __t22: u32 = pWk;
                        {
                            let _ = m.call(0x2d5c30, &[rt::sx(__t21), rt::sx(__t22)], &[]);
                        }
                    };
                }
                8i32 => {
                    {
                        let __t23: u32 = this;
                        let __t24: u32 = pWk;
                        {
                            let _ = m.call(0x2e0d70, &[rt::sx(__t23), rt::sx(__t24)], &[]);
                        }
                    };
                }
                9i32 => {
                    {
                        let __t25: u32 = this;
                        let __t26: u32 = pWk;
                        {
                            let _ = m.call(0x2df810, &[rt::sx(__t25), rt::sx(__t26)], &[]);
                        }
                    };
                }
                10i32 => {
                    {
                        let __t27: u32 = this;
                        let __t28: u32 = pWk;
                        {
                            let _ = m.call(0x2c8c50, &[rt::sx(__t27), rt::sx(__t28)], &[]);
                        }
                    };
                }
                11i32 => {
                    {
                        let __t29: u32 = this;
                        let __t30: u32 = pWk;
                        {
                            let _ = m.call(0x2c5580, &[rt::sx(__t29), rt::sx(__t30)], &[]);
                        }
                    };
                }
                12i32 => {
                    {
                        let __t31: u32 = this;
                        let __t32: u32 = pWk;
                        {
                            let _ = m.call(0x2c36f0, &[rt::sx(__t31), rt::sx(__t32)], &[]);
                        }
                    };
                }
                13i32 => {
                    {
                        let __t33: u32 = this;
                        let __t34: u32 = pWk;
                        {
                            let _ = m.call(0x2d41b0, &[rt::sx(__t33), rt::sx(__t34)], &[]);
                        }
                    };
                }
                14i32 => {
                    {
                        let __t35: u32 = this;
                        let __t36: u32 = pWk;
                        {
                            let _ = m.call(0x2d1fd0, &[rt::sx(__t35), rt::sx(__t36)], &[]);
                        }
                    };
                }
                15i32 => {
                    {
                        let __t37: u32 = this;
                        let __t38: u32 = pWk;
                        {
                            let _ = m.call(0x2de220, &[rt::sx(__t37), rt::sx(__t38)], &[]);
                        }
                    };
                }
                16i32 => {
                    {
                        let __t39: u32 = this;
                        let __t40: u32 = pWk;
                        {
                            let _ = m.call(0x2bedf0, &[rt::sx(__t39), rt::sx(__t40)], &[]);
                        }
                    };
                }
                17i32 => {
                    {
                        let __t41: u32 = this;
                        let __t42: u32 = pWk;
                        {
                            let _ = m.call(0x2cde50, &[rt::sx(__t41), rt::sx(__t42)], &[]);
                        }
                    };
                }
                18i32 => {
                    {
                        let __t43: u32 = this;
                        let __t44: u32 = pWk;
                        {
                            let _ = m.call(0x2cef40, &[rt::sx(__t43), rt::sx(__t44)], &[]);
                        }
                    };
                }
                19i32 => {
                    {
                        let __t45: u32 = this;
                        let __t46: u32 = pWk;
                        {
                            let _ = m.call(0x2c7060, &[rt::sx(__t45), rt::sx(__t46)], &[]);
                        }
                    };
                }
                20i32 => {
                    {
                        let __t47: u32 = this;
                        let __t48: u32 = pWk;
                        {
                            let _ = m.call(0x2be0e0, &[rt::sx(__t47), rt::sx(__t48)], &[]);
                        }
                    };
                }
                21i32 => {
                    {
                        let __t49: u32 = this;
                        let __t50: u32 = pWk;
                        {
                            let _ = m.call(0x2bdb70, &[rt::sx(__t49), rt::sx(__t50)], &[]);
                        }
                    };
                }
                22i32 => {
                    {
                        let __t51: u32 = this;
                        let __t52: u32 = pWk;
                        {
                            let _ = m.call(0x2d8b40, &[rt::sx(__t51), rt::sx(__t52)], &[]);
                        }
                    };
                }
                23i32 => {
                    {
                        let __t53: u32 = this;
                        let __t54: u32 = pWk;
                        {
                            let _ = m.call(0x2daeb0, &[rt::sx(__t53), rt::sx(__t54)], &[]);
                        }
                    };
                }
                _ => {}
            }
        }
        if !(((m.r_u16(pWk.wrapping_add(4 /* SCREFC_WORK::attr */)) as i32) & 0x1000i32) != 0) {
            {
                let __a = pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */);
                let __v = {
                    let __t55: u32 = this;
                    (m.call(0x2e2cb0, &[rt::sx(__t55)], &[]).0 as u32)
                };
                m.w_u32(__a, __v);
            }
        } else {
            m.w_u32(pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */), 0x0u32);
        }
    }
    if (m.r_u32(pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */)) != 0) {
        {
            let __t56: u32 = this;
            let __t57: u32 = m.r_u32(pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */));
            apply_effect_2e4960__screfc_set_module(m, __t56, __t57)
        };
        's0: {
            match (m.r_u8(pWk /* SCREFC_WORK::id */) as i32) {
                7i32 => {
                    {
                        let __t58: u32 = this;
                        let __t59: u32 = pWk;
                        {
                            let _ = m.call(0x2d5670, &[rt::sx(__t58), rt::sx(__t59)], &[]);
                        }
                    };
                }
                11i32 => {
                    {
                        let __t60: u32 = this;
                        let __t61: u32 = pWk;
                        {
                            let _ = m.call(0x2c5350, &[rt::sx(__t60), rt::sx(__t61)], &[]);
                        }
                    };
                }
                12i32 => {
                    {
                        let __t62: u32 = this;
                        let __t63: u32 = pWk;
                        {
                            let _ = m.call(0x2c3070, &[rt::sx(__t62), rt::sx(__t63)], &[]);
                        }
                    };
                }
                13i32 => {
                    {
                        let __t64: u32 = this;
                        let __t65: u32 = pWk;
                        {
                            let _ = m.call(0x2d3a50, &[rt::sx(__t64), rt::sx(__t65)], &[]);
                        }
                    };
                }
                14i32 => {
                    {
                        let __t66: u32 = this;
                        let __t67: u32 = pWk;
                        {
                            let _ = m.call(0x2d1830, &[rt::sx(__t66), rt::sx(__t67)], &[]);
                        }
                    };
                }
                17i32 => {
                    {
                        let __t68: u32 = this;
                        let __t69: u32 = pWk;
                        {
                            let _ = m.call(0x2cd950, &[rt::sx(__t68), rt::sx(__t69)], &[]);
                        }
                    };
                }
                18i32 => {}
                19i32 => {
                    {
                        let __t70: u32 = this;
                        let __t71: u32 = pWk;
                        {
                            let _ = m.call(0x2c6910, &[rt::sx(__t70), rt::sx(__t71)], &[]);
                        }
                    };
                }
                20i32 => {
                    {
                        let __t72: u32 = this;
                        let __t73: u32 = pWk;
                        {
                            let _ = m.call(0x2bded0, &[rt::sx(__t72), rt::sx(__t73)], &[]);
                        }
                    };
                }
                22i32 => {
                    {
                        let __t74: u32 = this;
                        let __t75: u32 = pWk;
                        {
                            let _ = m.call(0x2d8a10, &[rt::sx(__t74), rt::sx(__t75)], &[]);
                        }
                    };
                }
                23i32 => {
                    {
                        let __t76: u32 = this;
                        let __t77: u32 = pWk;
                        {
                            let _ = m.call(0x2dad50, &[rt::sx(__t76), rt::sx(__t77)], &[]);
                        }
                    };
                }
                _ => {}
            }
        }
        m.w_u32(
            this.wrapping_add(0x7840 /* classSCREFC::mpModule */),
            0x0u32,
        );
    }
    if !(((m.r_u16(pWk.wrapping_add(4 /* SCREFC_WORK::attr */)) as i32) & 0x800i32) != 0) {
        {
            let __t78: u32 = this;
            let __t79: u32 = m.r_u32(pWk.wrapping_add(0xc /* SCREFC_WORK::pModule */));
            {
                let _ = m.call(0x2e2ae0, &[rt::sx(__t78), rt::sx(__t79)], &[]);
            }
        };
    }
    if (((m.r_u16(pWk.wrapping_add(4 /* SCREFC_WORK::attr */)) as i32) & 0x4000i32) != 0) {
        {
            let __t80: u32 = this;
            let __t81: i32 = 2i32;
            {
                let _ = m.call(0x2e29b0, &[rt::sx(__t80), __t81 as i64 as u64], &[]);
            }
        };
        m.w_u8(this.wrapping_add(0x7845 /* classSCREFC::mPost_done */), 1u8);
    }
    return 0u32;
}

fn apply_effect_2e4960__screfc_set_module(m: &mut Mem<'_>, this: u32, mut pM: u32) {
    if (pM != 0) {
        m.w_u32(this.wrapping_add(0x7840 /* classSCREFC::mpModule */), pM);
        {
            let __a = (m.r_u32(this.wrapping_add(0x7840 /* classSCREFC::mpModule */)))
                .wrapping_add(off!(SCREFC_MODULE, pBase));
            let __v = {
                let __a = ((m.r_u32(this.wrapping_add(0x7840 /* classSCREFC::mpModule */)))
                    .wrapping_add(off!(SCREFC_MODULE, pData)))
                .wrapping_add(
                    (m.r_u32(this.wrapping_add(0x7848 /* classSCREFC::mFrame */))).wrapping_mul(4),
                );
                m.r_u32(__a)
            };
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32(this.wrapping_add(0x7840 /* classSCREFC::mpModule */)))
                .wrapping_add(off!(SCREFC_MODULE, mark_pt));
            let __v = 0u16;
            m.w_u16(__a, __v);
        }
    }
}

fn apply_effect_2e4960__screfc_free_module(m: &mut Mem<'_>, this: u32, mut pM: u32) {
    if (pM != 0) {
        if (m.r_u32(pM.wrapping_add(off!(SCREFC_MODULE, pData))) != 0) {
            {
                let __a = (this.wrapping_add(0x7400 /* classSCREFC::mFree */)).wrapping_add(
                    ({
                        let __t1 = this.wrapping_add(0x7800 /* classSCREFC::mFree_num */);
                        let __t2: u32 = m.r_u32(__t1);
                        {
                            let __a = __t1;
                            let __v = (m.r_u32(__t1)).wrapping_add(1u32);
                            m.w_u32(__a, __v);
                        }
                        __t2
                    })
                    .wrapping_mul(4),
                );
                let __v = m.r_u32(pM.wrapping_add(off!(SCREFC_MODULE, pData)));
                m.w_u32(__a, __v);
            }
        }
        if (m.r_u32((pM.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(4)) != 0) {
            {
                let __a = ((this.wrapping_add(0x7400 /* classSCREFC::mFree */))
                    .wrapping_add(0x200))
                .wrapping_add(
                    ({
                        let __t3 = (this.wrapping_add(0x7800 /* classSCREFC::mFree_num */))
                            .wrapping_add(4);
                        let __t4: u32 = m.r_u32(__t3);
                        {
                            let __a = __t3;
                            let __v = (m.r_u32(__t3)).wrapping_add(1u32);
                            m.w_u32(__a, __v);
                        }
                        __t4
                    })
                    .wrapping_mul(4),
                );
                let __v = m.r_u32((pM.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(4));
                m.w_u32(__a, __v);
            }
        }
        m.w_u32(pM.wrapping_add(off!(SCREFC_MODULE, pData)), 0x0u32);
        m.w_u32(
            (pM.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(4),
            0x0u32,
        );
    }
}

pub(super) fn run_2e4960(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(apply_effect_2e4960_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SCREFC_MODULE, mark_pt) == 0xe);
    assert!(core::mem::offset_of!(sor_types::SCREFC_MODULE, pBase) == 0x8);
    assert!(core::mem::offset_of!(sor_types::SCREFC_MODULE, pData) == 0x0);
};

/// `classSCREFC::move` at `0x2e5460` (1236 bytes), from `c_screfc/2e5460_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_2e5460(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    move_2e5460_body(&mut m, this)
}

fn move_2e5460_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let fp = m.enter(0x4c8);
    let mut pStart: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut j: u32 = 0u32;
    let mut k: u32 = 0u32;
    let mut n: u32 = 0u32;
    let mut pE: u32 = 0u32;
    let mut ppA: u32 = 0u32;
    let mut ppB: u32 = 0u32;
    let mut pA: u32 = 0u32;
    let mut pB: u32 = 0u32;
    let mut lv: u32 = 0u32;
    let mut m_: u32 = 0u32;
    let mut pNum: u32 = 0u32;
    let mut n_2: u32 = 0u32;
    let mut b: u32 = 0u32;
    let mut pF: u32 = 0u32;
    {
        let __a = (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x28 /* SCREFC_PKT_STATE::mBuff_no */);
        let __v = (m.r_u8(0x4ea140u32.wrapping_add(0xa /* classSYSTEM::mDraw_no */)) as u32);
        m.w_u32(__a, __v);
    }
    if !({
        let __t1: u32 = this;
        (m.call(0x2e6460, &[rt::sx(__t1)], &[]).0 as i32)
    } != 0)
    {
        {
            let __r = 0i32;
            m.leave(fp);
            return __r;
        }
    }
    pStart = (((m.r_u32(0x4ecd3cu32) as u32).wrapping_add(15u32) & 0xfffffff0u32) as u32);
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
        pStart,
    );
    if (m.r_u8(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x25 /* SCREFC_PKT_STATE::mCache_sw */),
    ) != 0)
    {
        if (m.r_u8(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x26 /* SCREFC_PKT_STATE::mCache_old */),
        ) != 0)
        {
            m.w_u8(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x26 /* SCREFC_PKT_STATE::mCache_old */),
                0u8,
            );
            {
                let __t2: u32 = this;
                move_2e5460__screfc_cache_clear(m, __t2)
            };
        }
    } else {
        if ((m.r_u8(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x26 /* SCREFC_PKT_STATE::mCache_old */),
        ) as i32)
            != 1i32)
        {
            m.w_u8(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x26 /* SCREFC_PKT_STATE::mCache_old */),
                1u8,
            );
            {
                let __t3: u32 = this;
                move_2e5460__screfc_cache_clear(m, __t3)
            };
        }
    }
    let _ = {
        let __t4: u32 = (fp + 0);
        let __t5: i32 = 0i32;
        let __t6: u32 = 0x480u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6)],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t7: u32 = (fp + 0x480);
        let __t8: i32 = 0i32;
        let __t9: u32 = 0x48u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t7), __t8 as i64 as u64, rt::sx(__t9)],
            &[],
        )
        .0 as u32)
    };
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 16u32) {
            break;
        }
        pE = (this/* classSCREFC::mEffect */).wrapping_add(i.wrapping_mul(0x200));
        if ((m.r_u8(pE /* SCREFC_EFFECT::mUse */) != 0)
            && (m.r_u8(pE.wrapping_add(3 /* SCREFC_EFFECT::mOn */)) != 0))
        {
            {
                let __a = (fp + 0).wrapping_add(
                    (((m.r_u8(pE.wrapping_add(1 /* SCREFC_EFFECT::mLevel */)) as i32)
                        .wrapping_mul(16i32) as u32)
                        .wrapping_add({
                            let __a = (fp + 0x480).wrapping_add(
                                (m.r_u8(pE.wrapping_add(1 /* SCREFC_EFFECT::mLevel */)) as u32)
                                    .wrapping_mul(4),
                            );
                            m.r_u32(__a)
                        }))
                    .wrapping_mul(4),
                );
                let __v = pE;
                m.w_u32(__a, __v);
            }
            {
                let __t10 = (fp + 0x480).wrapping_add(
                    (m.r_u8(pE.wrapping_add(1 /* SCREFC_EFFECT::mLevel */)) as u32).wrapping_mul(4),
                );
                {
                    let __a = __t10;
                    let __v = (m.r_u32(__t10)).wrapping_add(1u32);
                    m.w_u32(__a, __v);
                }
            }
        }
        i = i.wrapping_add(1u32);
    }
    {
        pNum = (fp + 0x480);
        {
            let __t11: u32 = (fp + 0);
            let __t12: u32 = pNum;
            move_2e5460__effect_sort(m, __t11, __t12)
        };
        lv = 0u32;
        'l0: loop {
            m.step();
            if !(lv < 18u32) {
                break;
            }
            if (m.r_u32(pNum) != 0) {
                {
                    let __t13: u32 = this;
                    move_2e5460__screfc_begin_packet(m, __t13)
                };
                {
                    let __t14: u32 = this;
                    {
                        let _ = m.call(0x2e5310, &[rt::sx(__t14)], &[]);
                    }
                };
                m_ = 0u32;
                'l1: loop {
                    m.step();
                    if !(m_ < m.r_u32(pNum)) {
                        break;
                    }
                    {
                        let __t15: u32 = this;
                        let __t16: u32 = m.r_u32((fp + 0).wrapping_add(
                            ((lv.wrapping_mul(16u32)).wrapping_add(m_)).wrapping_mul(4),
                        ));
                        {
                            let _ = m.call(0x2e4960, &[rt::sx(__t15), rt::sx(__t16)], &[]);
                        }
                    };
                    m_ = m_.wrapping_add(1u32);
                }
                {
                    let __t17: u32 = this;
                    {
                        let _ = m.call(0x2e5070, &[rt::sx(__t17)], &[]);
                    }
                };
                let _ = {
                    let __t18: u32 = this;
                    let __t19: i32 = (lv as i32);
                    (m.call(0x2e4770, &[rt::sx(__t18), __t19 as i64 as u64], &[])
                        .0 as u32)
                };
            }
            pNum = pNum.wrapping_add(4);
            lv = lv.wrapping_add(1u32);
        }
    }
    if (m.r_u32(this.wrapping_add(0x78b8 /* classSCREFC::mDebug */)) != 0) {
        {
            let __t20: u32 = this;
            move_2e5460__screfc_begin_packet(m, __t20)
        };
        {
            let __t21: u32 = this;
            {
                let _ = m.call(0x2e5310, &[rt::sx(__t21)], &[]);
            }
        };
        {
            let __t22: u32 = this;
            let __t23: u32 = m.r_u32(this.wrapping_add(0x78b8 /* classSCREFC::mDebug */));
            {
                let _ = m.call(0x2b8cf0, &[rt::sx(__t22), rt::sx(__t23)], &[]);
            }
        };
        {
            let __t24: u32 = this;
            {
                let _ = m.call(0x2e5070, &[rt::sx(__t24)], &[]);
            }
        };
        let _ = {
            let __t25: u32 = this;
            let __t26: i32 = 15i32;
            (m.call(0x2e4770, &[rt::sx(__t25), __t26 as i64 as u64], &[])
                .0 as u32)
        };
    }
    {
        b = m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x28 /* SCREFC_PKT_STATE::mBuff_no */),
        );
        pF = (this.wrapping_add(0x7800 /* classSCREFC::mFree_num */))
            .wrapping_add(b.wrapping_mul(4u32));
        n_2 = 0u32;
        'l0: loop {
            m.step();
            if !(n_2 < m.r_u32(pF)) {
                break;
            }
            {
                let __t27: u32 = 0x4bd6c0u32;
                let __t28: u32 = m.r_u32(
                    ((this.wrapping_add(0x7400 /* classSCREFC::mFree_list */))
                        .wrapping_add(b.wrapping_mul(0x200)))
                    .wrapping_add(n_2.wrapping_mul(4)),
                );
                {
                    let _ = m.call(0x12c5c0, &[rt::sx(__t27), rt::sx(__t28)], &[]);
                }
            };
            n_2 = n_2.wrapping_add(1u32);
        }
        m.w_u32(pF, 0u32);
    }
    {
        let __a = 0x4ecd3cu32;
        let __v = (m.r_u32(
            (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
        ))
        .wrapping_add(0x10);
        m.w_u32(__a, __v);
    }
    m.w_u8(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x24 /* SCREFC_PKT_STATE::za_cache */),
        0u8,
    );
    {
        let __r = (rt::div_s32(
            ((m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
            ))
            .wrapping_sub(pStart) as i32
                / 1),
            16i32,
        ))
        .wrapping_add(1i32);
        m.leave(fp);
        return __r;
    }
}

fn move_2e5460__screfc_cache_clear(m: &mut Mem<'_>, this: u32) {
    let mut i: u32 = 0u32;
    let mut pE: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 16u32) {
            break;
        }
        pE = (this/* classSCREFC::mEffect */).wrapping_add(i.wrapping_mul(0x200));
        if ((m.r_u8(pE /* SCREFC_EFFECT::mUse */) != 0)
            && (((m.r_u16(pE.wrapping_add(4 /* SCREFC_EFFECT::mFlag */)) as i32) & 32i32) != 0))
        {
            pMod = m.r_u32(pE.wrapping_add(0xc /* SCREFC_EFFECT::pModule */));
            if (pMod != 0) {
                if (m.r_u32(pMod.wrapping_add(off!(SCREFC_MODULE, pData))) != 0) {
                    {
                        let __a = (this.wrapping_add(0x7400 /* classSCREFC::mFree_list */))
                            .wrapping_add(
                                ({
                                    let __t1 =
                                        this.wrapping_add(0x7800 /* classSCREFC::mFree_num */);
                                    let __t2: u32 = m.r_u32(__t1);
                                    {
                                        let __a = __t1;
                                        let __v = (m.r_u32(__t1)).wrapping_add(1u32);
                                        m.w_u32(__a, __v);
                                    }
                                    __t2
                                })
                                .wrapping_mul(4),
                            );
                        let __v = m.r_u32(pMod.wrapping_add(off!(SCREFC_MODULE, pData)));
                        m.w_u32(__a, __v);
                    }
                }
                if (m.r_u32((pMod.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(4)) != 0) {
                    {
                        let __a = ((this.wrapping_add(0x7400 /* classSCREFC::mFree_list */))
                            .wrapping_add(0x200))
                        .wrapping_add(
                            ({
                                let __t3 = (this
                                    .wrapping_add(0x7800 /* classSCREFC::mFree_num */))
                                .wrapping_add(4);
                                let __t4: u32 = m.r_u32(__t3);
                                {
                                    let __a = __t3;
                                    let __v = (m.r_u32(__t3)).wrapping_add(1u32);
                                    m.w_u32(__a, __v);
                                }
                                __t4
                            })
                            .wrapping_mul(4),
                        );
                        let __v = m
                            .r_u32((pMod.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(4));
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u32(pMod.wrapping_add(off!(SCREFC_MODULE, pData)), 0x0u32);
                m.w_u32(
                    (pMod.wrapping_add(off!(SCREFC_MODULE, pData))).wrapping_add(4),
                    0x0u32,
                );
            }
            m.w_u32(pE.wrapping_add(0xc /* SCREFC_EFFECT::pModule */), 0x0u32);
        }
        i = i.wrapping_add(1u32);
    }
}

fn move_2e5460__screfc_begin_packet(m: &mut Mem<'_>, this: u32) {
    let mut p: u32 = 0u32;
    p = m.r_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x1c /* SCREFC_PKT_STATE::pCur */),
        p.wrapping_add(0x10),
    );
    m.w_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x14 /* SCREFC_PKT_STATE::pTop */),
        p,
    );
    if ((m.r_u32(
        (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
            .wrapping_add(0x18 /* SCREFC_PKT_STATE::pOt */),
    ) as u32)
        == 0u32)
    {
        {
            let __a = (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                .wrapping_add(0x18 /* SCREFC_PKT_STATE::pOt */);
            let __v = m.r_u32(
                (this.wrapping_add(0x7820 /* classSCREFC::pkt */))
                    .wrapping_add(0x14 /* SCREFC_PKT_STATE::pTop */),
            );
            m.w_u32(__a, __v);
        }
    }
}

fn move_2e5460__effect_sort(m: &mut Mem<'_>, mut pL: u32, mut pN: u32) {
    let mut i: u32 = 0u32;
    let mut n: u32 = 0u32;
    let mut j: i32 = 0i32;
    let mut k: u32 = 0u32;
    let mut pNum: u32 = 0u32;
    let mut pList: u32 = 0u32;
    let mut o: u32 = 0u32;
    let mut pBase: u32 = 0u32;
    i = 0u32;
    pNum = pN;
    pList = pL;
    'l0: loop {
        m.step();
        if !(i < 18u32) {
            break;
        }
        n = m.r_u32(pNum);
        if (n != 0) {
            j = 0i32;
            'l1: loop {
                m.step();
                if !((j as u32) < n) {
                    break;
                }
                o = (j.wrapping_mul(4i32) as u32);
                k = 0u32;
                'l2: loop {
                    m.step();
                    if !(k < n) {
                        break;
                    }
                    pBase = pList;
                    {
                        let __t1: u32 = pBase;
                        let __t2: u32 = o;
                        let __t3: u32 = k;
                        move_2e5460__sort_pair42(m, __t1, __t2, __t3)
                    };
                    k = k.wrapping_add(1u32);
                }
                j = j.wrapping_add(1i32);
            }
        }
        i = i.wrapping_add(1u32);
        pNum = pNum.wrapping_add(4);
        pList = pList.wrapping_add(0x40);
    }
}

fn move_2e5460__sort_pair42(m: &mut Mem<'_>, mut pBase: u32, mut o: u32, mut k: u32) {
    let mut pA: u32 = 0u32;
    let mut pB: u32 = 0u32;
    if (({
        let __a = (m.r_u32(pBase.wrapping_add(o))).wrapping_add(2 /* SCREFC_EFFECT::mPri */);
        m.r_u8(__a)
    } as i32)
        < ({
            let __a = (m.r_u32(pBase.wrapping_add(k.wrapping_mul(4))))
                .wrapping_add(2 /* SCREFC_EFFECT::mPri */);
            m.r_u8(__a)
        } as i32))
    {
        pA = m.r_u32(pBase.wrapping_add(k.wrapping_mul(4)));
        pB = m.r_u32(pBase.wrapping_add(o));
        m.w_u32(pBase.wrapping_add(o), pA);
        m.w_u32(pBase.wrapping_add(k.wrapping_mul(4)), pB);
    }
}

pub(super) fn run_2e5460(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(move_2e5460_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SCREFC_MODULE, pData) == 0x0);
};

/// `classSCREFC::create` at `0x2e6170` (424 bytes), from `c_screfc/2e6170_create.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn create_2e6170(g: &mut dyn Guest, this: u32, id: i32, local: bool) -> u32 {
    let mut m = Mem::new(g);
    create_2e6170_body(&mut m, this, id, local)
}

fn create_2e6170_body(m: &mut Mem<'_>, this: u32, mut id: i32, mut local: bool) -> u32 {
    let mut pWk: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut i_2: u32 = 0u32;
    pWk = 0x0u32;
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 16u32) {
            break;
        }
        if (((m.r_u8(((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* __anon_rec1::hdr */).wrapping_add(off!(SCREFC_HDR, id))) as i32) == (id & 0xff)) && (((m.r_u16(((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* __anon_rec1::hdr */).wrapping_add(off!(SCREFC_HDR, attr))) as i32) & 64i32) != 0)) {
            return 0x0u32;
        }
        if ((m.r_u8(((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* __anon_rec1::hdr */).wrapping_add(off!(SCREFC_HDR, id))) as i32) == 0i32) {
            pWk = (this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* __anon_rec1::hdr */;
            break 'l0;
        }
        i = i.wrapping_add(1u32);
    }
    if ((pWk as u32) == 0u32) {
        {
            let __t1: u32 = 0x4a08b0u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t1)], &[]);
            }
        };
        return 0x0u32;
    }
    {
        let __t2: u32 = this;
        let __t3: u32 = pWk;
        let __t4: u8 = (id as u8);
        {
            let _ = m.call(0x2e3240, &[rt::sx(__t2), rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    if local {
        {
            let __t5 = pWk.wrapping_add(off!(SCREFC_HDR, attr));
            {
                let __a = __t5;
                let __v = (((m.r_u16(__t5) as i32) | 0x2000i32) as u16);
                m.w_u16(__a, __v);
            }
        }
    }
    if (((m.r_u16(pWk.wrapping_add(off!(SCREFC_HDR, attr))) as i32) & 0x8000i32) != 0) {
        i_2 = 0u32;
        'l0: loop {
            m.step();
            if !(i_2 < 16u32) {
                break;
            }
            if ((((this /* classSCREFC::mWork */).wrapping_add(i_2.wrapping_mul(0x200)) /* __anon_rec1::hdr */ as u32) != (pWk as u32)) && (((m.r_u16(((this /* classSCREFC::mWork */).wrapping_add(i_2.wrapping_mul(0x200)) /* __anon_rec1::hdr */).wrapping_add(off!(SCREFC_HDR, attr))) as i32) & 0x8000i32) != 0)) {
                {
                    let __t6: u32 = this;
                    let __t7: u32 = pWk;
                    create_2e6170__screfc_remove(m, __t6, __t7)
                };
                return 0x0u32;
            }
            i_2 = i_2.wrapping_add(1u32);
        }
    }
    return pWk;
}

fn create_2e6170__screfc_remove(m: &mut Mem<'_>, this: u32, mut h: u32) {
    let mut pp: u32 = 0u32;
    let mut x: u32 = 0u32;
    let mut n: i32 = 0i32;
    let mut y: u32 = 0u32;
    let mut n_2: i32 = 0i32;
    pp = m.r_u32(h.wrapping_add(off!(SCREFC_HDR, pModule)));
    if ((pp as u32) != 0u32) {
        x = m.r_u32(pp);
        if ((x as u32) != 0u32) {
            n = m.r_i32(this.wrapping_add(0x7800));
            m.w_i32(this.wrapping_add(0x7800), n.wrapping_add(1i32));
            m.w_u32(
                (this.wrapping_add(0x7400)).wrapping_add((n as u32).wrapping_mul(4)),
                x,
            );
        }
        y = m.r_u32(pp.wrapping_add(4));
        if ((y as u32) != 0u32) {
            n_2 = m.r_i32(this.wrapping_add(0x7804));
            m.w_i32(this.wrapping_add(0x7804), n_2.wrapping_add(1i32));
            m.w_u32(
                (this.wrapping_add(0x7600)).wrapping_add((n_2 as u32).wrapping_mul(4)),
                y,
            );
        }
        m.w_u32(pp, 0x0u32);
        m.w_u32(pp.wrapping_add(4), 0x0u32);
    }
    if (((m.r_u16(h.wrapping_add(off!(SCREFC_HDR, attr))) as i32) & 0x8000i32) != 0i32) {
        m.w_u8(this.wrapping_add(0x7845), 0u8);
    }
    m.w_u32(h.wrapping_add(off!(SCREFC_HDR, pModule)), 0x0u32);
    m.w_u8(h.wrapping_add(off!(SCREFC_HDR, id)), 0u8);
    m.w_u16(h.wrapping_add(off!(SCREFC_HDR, attr)), 0u16);
}

pub(super) fn run_2e6170(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(create_2e6170_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) != 0,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SCREFC_HDR, attr) == 0x4);
    assert!(core::mem::offset_of!(sor_types::SCREFC_HDR, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::SCREFC_HDR, pModule) == 0xc);
};

/// `classSCREFC::init` at `0x2e6390` (196 bytes), from `c_screfc/2e6390_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_2e6390(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    init_2e6390_body(&mut m, this)
}

fn init_2e6390_body(m: &mut Mem<'_>, this: u32) {
    let mut self_: u32 = 0u32;
    self_ = this;
    let _ = {
        let __t1: i32 = (self_ as i32);
        let __t2: i32 = 0i32;
        let __t3: i32 = 0x2000i32;
        (m.call(
            0x125d58,
            &[__t1 as i64 as u64, __t2 as i64 as u64, __t3 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t4: i32 = (self_.wrapping_add(0x2000) as i32);
        let __t5: i32 = 0i32;
        let __t6: i32 = 0x5400i32;
        (m.call(
            0x125d58,
            &[__t4 as i64 as u64, __t5 as i64 as u64, __t6 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t7: i32 = (self_.wrapping_add(0x7808) as i32);
        let __t8: i32 = 0i32;
        let __t9: i32 = 20i32;
        (m.call(
            0x125d58,
            &[__t7 as i64 as u64, __t8 as i64 as u64, __t9 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t10: i32 = (self_.wrapping_add(0x7800) as i32);
        let __t11: i32 = 0i32;
        let __t12: i32 = 8i32;
        (m.call(
            0x125d58,
            &[
                __t10 as i64 as u64,
                __t11 as i64 as u64,
                __t12 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t13: i32 = (self_.wrapping_add(0x7820) as i32);
        let __t14: i32 = 0i32;
        let __t15: i32 = 48i32;
        (m.call(
            0x125d58,
            &[
                __t13 as i64 as u64,
                __t14 as i64 as u64,
                __t15 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t16: i32 = (self_.wrapping_add(0x7850) as i32);
        let __t17: i32 = 0i32;
        let __t18: i32 = 96i32;
        (m.call(
            0x125d58,
            &[
                __t16 as i64 as u64,
                __t17 as i64 as u64,
                __t18 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    m.w_u32(self_.wrapping_add(0x78c0), 0u32);
    m.w_u32(self_.wrapping_add(0x78cc), 0u32);
    m.w_u32(self_.wrapping_add(0x78c4), 224u32);
    m.w_u32(self_.wrapping_add(0x78c8), 0x200u32);
    m.w_u32(self_.wrapping_add(0x78b8), 0u32);
    m.w_u32(self_.wrapping_add(0x78b4), 8u32);
    m.w_u8(self_.wrapping_add(0x7846), 1u8);
    m.w_u8(self_.wrapping_add(0x7844), 0u8);
    m.w_u8(self_.wrapping_add(0x7845), 0u8);
    m.w_u32(self_.wrapping_add(0x78d0), 0x1efcu32);
    let _ = {
        let __t19: u32 = self_;
        let __t20: i32 = 1i32;
        let __t21: i32 = 0i32;
        (m.call(
            0x2e6170,
            &[rt::sx(__t19), __t20 as i64 as u64, __t21 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    return;
}

pub(super) fn run_2e6390(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_2e6390_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classSCREFC::application_move` at `0x2e6460` (896 bytes), from `c_screfc/2e6460_application_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn application_move_2e6460(g: &mut dyn Guest, this: u32) -> u8 {
    let mut m = Mem::new(g);
    application_move_2e6460_body(&mut m, this)
}

fn application_move_2e6460_body(m: &mut Mem<'_>, this: u32) -> u8 {
    let mut i: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    let mut pWk: u32 = 0u32;
    let mut j: u32 = 0u32;
    let mut pM: u32 = 0u32;
    if (!((m.r_u32(0x4ea198u32) & 0x4000u32) != 0) && ((m.r_u32(0x4bd330u32) & 8u32) != 0)) {
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) ^ 0x2000u32);
            m.w_u32(__a, __v);
        }
    }
    if ((m.r_u32(0x4ea168u32) & 0x2000u32) != 0) {
        return 0u8;
    }
    if ((((m.r_u32(0x4ea1a0u32) & 0x200u32) != 0)
        && (m.r_u32(this.wrapping_add(0x78c8 /* classSCREFC::mScr_w */)) != 0x100u32))
        || (!((m.r_u32(0x4ea1a0u32) & 0x200u32) != 0)
            && (m.r_u32(this.wrapping_add(0x78c8 /* classSCREFC::mScr_w */)) != 0x200u32)))
    {
        i = 0u32;
        'l0: loop {
            m.step();
            if !(i < 16u32) {
                break;
            }
            if (m.r_u8(((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* SCREFC_WORK::hdr */).wrapping_add(off!(SCREFC_HDR, id))) != 0) {
                pMod = m.r_u32(((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* SCREFC_WORK::hdr */).wrapping_add(off!(SCREFC_HDR, pModule)));
                if (pMod != 0) {
                    if (m.r_u32(pMod /* SCREFC_MODULE::p0 */) != 0) {
                        {
                            let __a = (this.wrapping_add(0x7400 /* classSCREFC::mFree0 */)).wrapping_add(({
                            let __t1 = this.wrapping_add(0x7800 /* classSCREFC::mFree0_num */);
                            let __t2: i32 = m.r_i32(__t1);
                            {
                                let __a = __t1;
                                let __v = (m.r_i32(__t1)).wrapping_add(1i32);
                                m.w_i32(__a, __v);
                            }
                            __t2
                        } as u32).wrapping_mul(4));
                            let __v = m.r_u32(pMod /* SCREFC_MODULE::p0 */);
                            m.w_u32(__a, __v);
                        }
                    }
                    if (m.r_u32(pMod.wrapping_add(4 /* SCREFC_MODULE::p1 */)) != 0) {
                        {
                            let __a = (this.wrapping_add(0x7600 /* classSCREFC::mFree1 */)).wrapping_add(({
                            let __t3 = this.wrapping_add(0x7804 /* classSCREFC::mFree1_num */);
                            let __t4: i32 = m.r_i32(__t3);
                            {
                                let __a = __t3;
                                let __v = (m.r_i32(__t3)).wrapping_add(1i32);
                                m.w_i32(__a, __v);
                            }
                            __t4
                        } as u32).wrapping_mul(4));
                            let __v = m.r_u32(pMod.wrapping_add(4 /* SCREFC_MODULE::p1 */));
                            m.w_u32(__a, __v);
                        }
                    }
                    m.w_u32(pMod /* SCREFC_MODULE::p0 */, 0x0u32);
                    m.w_u32(pMod.wrapping_add(4 /* SCREFC_MODULE::p1 */), 0x0u32);
                }
                m.w_u32(((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* SCREFC_WORK::hdr */).wrapping_add(off!(SCREFC_HDR, pModule)), 0x0u32);
            }
            i = i.wrapping_add(1u32);
        }
        j = 0u32;
        'l0: loop {
            m.step();
            if !(j < 5u32) {
                break;
            }
            pM = m.r_u32(
                (this.wrapping_add(0x7808 /* classSCREFC::mpModule */))
                    .wrapping_add(j.wrapping_mul(4)),
            );
            if (pM != 0) {
                if (m.r_u32(pM /* SCREFC_MODULE::p0 */) != 0) {
                    {
                        let __a = (this.wrapping_add(0x7400 /* classSCREFC::mFree0 */))
                            .wrapping_add(
                                ({
                                    let __t5 = this
                                        .wrapping_add(0x7800 /* classSCREFC::mFree0_num */);
                                    let __t6: i32 = m.r_i32(__t5);
                                    {
                                        let __a = __t5;
                                        let __v = (m.r_i32(__t5)).wrapping_add(1i32);
                                        m.w_i32(__a, __v);
                                    }
                                    __t6
                                } as u32)
                                    .wrapping_mul(4),
                            );
                        let __v = m.r_u32(pM /* SCREFC_MODULE::p0 */);
                        m.w_u32(__a, __v);
                    }
                }
                if (m.r_u32(pM.wrapping_add(4 /* SCREFC_MODULE::p1 */)) != 0) {
                    {
                        let __a = (this.wrapping_add(0x7600 /* classSCREFC::mFree1 */))
                            .wrapping_add(
                                ({
                                    let __t7 = this
                                        .wrapping_add(0x7804 /* classSCREFC::mFree1_num */);
                                    let __t8: i32 = m.r_i32(__t7);
                                    {
                                        let __a = __t7;
                                        let __v = (m.r_i32(__t7)).wrapping_add(1i32);
                                        m.w_i32(__a, __v);
                                    }
                                    __t8
                                } as u32)
                                    .wrapping_mul(4),
                            );
                        let __v = m.r_u32(pM.wrapping_add(4 /* SCREFC_MODULE::p1 */));
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u32(pM /* SCREFC_MODULE::p0 */, 0x0u32);
                m.w_u32(pM.wrapping_add(4 /* SCREFC_MODULE::p1 */), 0x0u32);
            }
            m.w_u32(
                (this.wrapping_add(0x7808 /* classSCREFC::mpModule */))
                    .wrapping_add(j.wrapping_mul(4)),
                0x0u32,
            );
            j = j.wrapping_add(1u32);
        }
        if ((m.r_u32(0x4ea1a0u32) & 0x200u32) != 0) {
            m.w_u32(
                this.wrapping_add(0x78c8 /* classSCREFC::mScr_w */),
                0x100u32,
            );
        } else {
            m.w_u32(
                this.wrapping_add(0x78c8 /* classSCREFC::mScr_w */),
                0x200u32,
            );
        }
    }
    pWk = {
        let __t9: u32 = this;
        let __t10: i32 = 2i32;
        let __t11: u32 = 0x0u32;
        application_move_2e6460__screfc_search(m, __t9, __t10, __t11)
    };
    if !(pWk != 0) {
        pWk = {
            let __t12: u32 = this;
            let __t13: i32 = 2i32;
            let __t14: bool = true;
            (m.call(
                0x2e6170,
                &[rt::sx(__t12), __t13 as i64 as u64, __t14 as u64],
                &[],
            )
            .0 as u32)
        };
    }
    if ((m.r_u32(0x4ea1a0u32) & 0x1000000u32) != 0) {
        m.w_u8(pWk.wrapping_add(off!(SCREFC_HDR, active)), 0u8);
    } else {
        m.w_u8(pWk.wrapping_add(off!(SCREFC_HDR, active)), 1u8);
    }
    if ((m.r_u32(0x4ea170u32) & 0x10000u32) != 0) {
        i = 0u32;
        'l0: loop {
            m.step();
            if !(i < 16u32) {
                break;
            }
            {
                let __t15 = ((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* SCREFC_WORK::hdr */).wrapping_add(off!(SCREFC_HDR, attr));
                {
                    let __a = __t15;
                    let __v = (((m.r_u16(__t15) as i32) | 16i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            i = i.wrapping_add(1u32);
        }
    } else {
        i = 0u32;
        'l0: loop {
            m.step();
            if !(i < 16u32) {
                break;
            }
            {
                let __t16 = ((this /* classSCREFC::mWork */).wrapping_add(i.wrapping_mul(0x200)) /* SCREFC_WORK::hdr */).wrapping_add(off!(SCREFC_HDR, attr));
                {
                    let __a = __t16;
                    let __v = (((m.r_u16(__t16) as i32) & (-17i32)) as u16);
                    m.w_u16(__a, __v);
                }
            }
            i = i.wrapping_add(1u32);
        }
    }
    return 1u8;
}

fn application_move_2e6460__screfc_search(
    m: &mut Mem<'_>,
    this: u32,
    mut id: i32,
    mut pStart: u32,
) -> u32 {
    let mut start: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut p: u32 = 0u32;
    start = 0u32;
    if (pStart != 0) {
        start = ((pStart.wrapping_sub(this) as i32 / 16).wrapping_add(1i32) as u32);
    }
    i = start;
    'l0: loop {
        m.step();
        if !(i < 16u32) {
            break;
        }
        p = this.wrapping_add(i.wrapping_mul(0x200u32));
        if (((id as u8) as i32) == (m.r_u8(p.wrapping_add(off!(SCREFC_HDR, id))) as i32)) {
            return this.wrapping_add(i.wrapping_mul(0x200u32));
        }
        i = i.wrapping_add(1u32);
    }
    return 0x0u32;
}

pub(super) fn run_2e6460(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        application_move_2e6460_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
            as u64,
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SCREFC_HDR, active) == 0x3);
    assert!(core::mem::offset_of!(sor_types::SCREFC_HDR, attr) == 0x4);
    assert!(core::mem::offset_of!(sor_types::SCREFC_HDR, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::SCREFC_HDR, pModule) == 0xc);
};
