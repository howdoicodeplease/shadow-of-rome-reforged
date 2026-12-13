//! `c_em_controller` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `Em_control_code_cmd_prog` at `0x2376d0` (14048 bytes), from `c_em_controller/2376d0_Em_control_code_cmd_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - calls through a pointer: argument registers the declared type does not use are passed through from this function's own arguments, as the original leaves them
pub fn em_control_code_cmd_prog_2376d0(g: &mut dyn Guest, pEmc: u32, cmd: u32) -> i32 {
    let mut m = Mem::new(g);
    em_control_code_cmd_prog_2376d0_body(&mut m, pEmc, cmd)
}

fn em_control_code_cmd_prog_2376d0_body(m: &mut Mem<'_>, mut pEmc: u32, mut cmd: u32) -> i32 {
    let fp = m.enter(0x80);
    let mut end_status: i32 = 0i32;
    let mut stop_flag: i32 = 0i32;
    let mut d0: i32 = 0i32;
    let mut not_flag: u32 = 0u32;
    let mut d1: i32 = 0i32;
    let mut d2: i32 = 0i32;
    let mut d4: i32 = 0i32;
    let mut d3: i32 = 0i32;
    let mut d5: i32 = 0i32;
    let mut d7: i32 = 0i32;
    let mut ival64: i64 = 0i64;
    let mut ival64_1: i64 = 0i64;
    let mut correct_flag: i32 = 0i32;
    let mut pack: u32 = 0u32;
    let mut pWep: u32 = 0u32;
    let mut pObj: u32 = 0u32;
    let mut pChr: u32 = 0u32;
    let mut pWcore: u32 = 0u32;
    let mut pParam: u32 = 0u32;
    let mut pMdlset: u32 = 0u32;
    let mut pIndicator: u32 = 0u32;
    let mut pCtrl: u32 = 0u32;
    let mut _sh3: u32 = 0u32;
    let mut _sh13: u32 = 0u32;
    let mut pTbl: u32 = 0u32;
    let mut _sh124: Ps2F32 = Ps2F32::ZERO;
    let mut s6: i16 = 0i16;
    let mut _sh154: u32 = 0u32;
    let mut pEnv: u32 = 0u32;
    end_status = 0i32;
    correct_flag = 0i32;
    pCtrl = m.r_u32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mpReleation_adr)));
    pMdlset = 0x5201b0u32;
    pParam = (pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTask_param))).wrapping_add(({ let __a = (m.r_u32(pCtrl.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, id)); m.r_i8(__a) } as u32).wrapping_mul(0x64));
    's0: {
        match cmd {
            0u32 | 1u32 => {
            }
            16u32 => {
                pack = ({
                    let __t1: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t1)
                } as u32);
                d2 = {
                    let __t2: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t2)
                };
                d0 = ((pack & 0xffffu32) as i32);
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d4 = {
                    let __t3: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t3)
                };
                d3 = {
                    let __t4: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t4)
                };
                ival64 = ((d2 as i64).wrapping_shl(32u32) | ((d4 as i64) & 0xffffffffi64));
                correct_flag = {
                    let __t5: u32 = pCtrl;
                    let __t6: i32 = d0;
                    let __t7: i64 = ival64;
                    let __t8: i32 = d1;
                    (m.call(0x2921b0, &[rt::sx(__t5), __t6 as i64 as u64, __t7 as u64, __t8 as i64 as u64], &[]).0 as i32)
                };
                if !((correct_flag ^ 0i32) != 0) {
                    let _ = {
                        let __t9: u32 = pEmc;
                        let __t10: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t9), __t10 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            17u32 => {
                pack = ({
                    let __t11: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t11)
                } as u32);
                d0 = ((pack & 0xffffu32) as i32);
                d2 = {
                    let __t12: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t12)
                };
                d3 = {
                    let __t13: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t13)
                };
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                if (d2 == (-1i32)) {
                    _sh3 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                    if ({
                        let __t14: u32 = _sh3;
                        let __t15: i32 = d1;
                        (m.call(0x292100, &[rt::sx(__t14), __t15 as i64 as u64], &[]).0 as i32)
                    } == (-1i32)) {
                        correct_flag = 0i32;
                    } else {
                        correct_flag = 1i32;
                    }
                    d4 = 0i32;
                } else {
                    if (d2 == {
                        let __t16: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                        let __t17: i32 = d1;
                        (m.call(0x292100, &[rt::sx(__t16), __t17 as i64 as u64], &[]).0 as i32)
                    }) {
                        correct_flag = 1i32;
                    } else {
                        correct_flag = 0i32;
                    }
                }
                if !((correct_flag ^ d0) != 0) {
                    let _ = {
                        let __t18: u32 = pEmc;
                        let __t19: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t18), __t19 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            18u32 => {
                d0 = {
                    let __t20: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t20)
                };
                not_flag = 0u32;
                d1 = {
                    let __t21: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t21)
                };
                d3 = {
                    let __t22: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t22)
                };
                {
                    let __a = (fp + 4);
                    let __v = (m.r_u16(0x4be2e8u32) as i32);
                    m.w_i32(__a, __v);
                }
                's1: {
                    match d1 {
                        1i32 => {
                            if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target))) != 0) {
                                {
                                    let __t23: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)));
                                    let __t24: u32 = (fp + 0x10);
                                    let __t25: u32 = (fp + 4);
                                    em_control_code_cmd_prog_2376d0__work_pos_get(m, __t23, __t24, __t25)
                                };
                            } else {
                                not_flag = 1u32;
                            }
                        }
                        2i32 => {
                            if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpWeapon_target))) != 0) {
                                {
                                    let __t26: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpWeapon_target)));
                                    let __t27: u32 = (fp + 0x10);
                                    let __t28: u32 = (fp + 4);
                                    em_control_code_cmd_prog_2376d0__work_pos_get(m, __t26, __t27, __t28)
                                };
                            } else {
                                not_flag = 1u32;
                            }
                        }
                        4i32 => {
                            if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpDamage_target))) != 0) {
                                {
                                    let __t29: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpDamage_target)));
                                    let __t30: u32 = (fp + 0x10);
                                    let __t31: u32 = (fp + 4);
                                    em_control_code_cmd_prog_2376d0__work_pos_get(m, __t29, __t30, __t31)
                                };
                            } else {
                                not_flag = 1u32;
                            }
                        }
                        8i32 => {
                            if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpTouch_target))) != 0) {
                                {
                                    let __t32: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpTouch_target)));
                                    let __t33: u32 = (fp + 0x10);
                                    let __t34: u32 = (fp + 4);
                                    em_control_code_cmd_prog_2376d0__work_pos_get(m, __t32, __t33, __t34)
                                };
                            } else {
                                not_flag = 1u32;
                            }
                        }
                        16i32 => {
                            {
                                let __t35: u32 = (fp + 0x10);
                                let __t36: u32 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mDamage_pos_target));
                                em_control_code_cmd_prog_2376d0__scevu0copyvector(m, __t35, __t36)
                            };
                        }
                        32i32 => {
                            {
                                let __t37: u32 = (fp + 0x10);
                                let __t38: u32 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSound_target));
                                em_control_code_cmd_prog_2376d0__scevu0copyvector(m, __t37, __t38)
                            };
                        }
                        64i32 => {
                            if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCarry_target))) != 0) {
                                {
                                    let __t39: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCarry_target)));
                                    let __t40: u32 = (fp + 0x10);
                                    let __t41: u32 = (fp + 4);
                                    em_control_code_cmd_prog_2376d0__work_pos_get(m, __t39, __t40, __t41)
                                };
                            } else {
                                not_flag = 1u32;
                            }
                        }
                        256i32 => {
                            if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target))) != 0) {
                                {
                                    let __t42: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)));
                                    let __t43: u32 = (fp + 0x10);
                                    let __t44: u32 = (fp + 4);
                                    em_control_code_cmd_prog_2376d0__work_pos_get(m, __t42, __t43, __t44)
                                };
                            } else {
                                not_flag = 1u32;
                            }
                        }
                        512i32 => {
                            if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpOm_target))) != 0) {
                                _sh13 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpOm_target)));
                                {
                                    let __t45: u32 = _sh13;
                                    let __t46: u32 = (fp + 0x10);
                                    let __t47: u32 = (fp + 4);
                                    em_control_code_cmd_prog_2376d0__work_pos_get(m, __t45, __t46, __t47)
                                };
                            } else {
                                not_flag = 1u32;
                            }
                        }
                        _ => {}
                    }
                }
                if (not_flag == 0u32) {
                    if ({
                        let __t48: u32 = 0x526f20u32;
                        let __t49: i32 = m.r_i32((fp + 4));
                        let __t50: u32 = (fp + 0x10);
                        let __t51: i32 = 0i32;
                        (m.call(0x289a50, &[rt::sx(__t48), __t49 as i64 as u64, rt::sx(__t50), __t51 as i64 as u64], &[]).0 as i32)
                    } >= 0i32) {
                        correct_flag = 1i32;
                    }
                }
                correct_flag = (correct_flag ^ d0);
                if !(correct_flag != 0) {
                    let _ = {
                        let __t52: u32 = pEmc;
                        let __t53: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t52), __t53 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            19u32 => {
                d0 = {
                    let __t54: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t54)
                };
                d1 = {
                    let __t55: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t55)
                };
                if (d0 != {
                    let __t56: u32 = pCtrl;
                    (m.call(0x293390, &[rt::sx(__t56)], &[]).0 as i32)
                }) {
                    let _ = {
                        let __t57: u32 = pEmc;
                        let __t58: i32 = d1;
                        (m.call(0x22dca0, &[rt::sx(__t57), __t58 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            20u32 => {
                d0 = {
                    let __t59: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t59)
                };
                d1 = {
                    let __t60: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t60)
                };
                if ((m.r_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mEm_sys_call_no))) as i32) != d0) {
                    let _ = {
                        let __t61: u32 = pEmc;
                        let __t62: i32 = d1;
                        (m.call(0x22dca0, &[rt::sx(__t61), __t62 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            21u32 => {
                d0 = {
                    let __t63: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t63)
                };
                d1 = {
                    let __t64: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t64)
                };
                d7 = {
                    let __t65: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                    let __t66: i32 = d0;
                    (m.call(0x292100, &[rt::sx(__t65), __t66 as i64 as u64], &[]).0 as i32)
                };
                if (d7 == (-1i32)) {
                    d2 = (-1i32);
                } else {
                    if ((m.r_u64(0x434570u32.wrapping_add((d7 as u32).wrapping_mul(8))) & 0x40000000u64) != 0) {
                        d2 = 10i32;
                    } else {
                        if !((m.r_u64(0x434570u32.wrapping_add((d7 as u32).wrapping_mul(8))) & 0xf000000u64) != 0) {
                            d2 = (-1i32);
                        } else {
                            d2 = (-1i32);
                            pTbl = 0x458bf0u32;
                            'l1: loop {
                                m.step();
                                if !(((m.r_i16(pTbl /* WEP_ID_TBL::id */) as i32) != (-1i32))) {
                                    break;
                                }
                                if ((m.r_i16(pTbl /* WEP_ID_TBL::id */) as i32) == d7) {
                                    d2 = (m.r_i16(pTbl.wrapping_add(2 /* WEP_ID_TBL::val */)) as i32);
                                    break 'l1;
                                }
                                pTbl = pTbl.wrapping_add(4);
                            }
                        }
                    }
                }
                if (d2 == (-1i32)) {
                    let _ = {
                        let __t67: u32 = pEmc;
                        let __t68: i32 = d1;
                        (m.call(0x22dca0, &[rt::sx(__t67), __t68 as i64 as u64], &[]).0 as u32)
                    };
                } else {
                    m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mAtck_type_reg)), (d2 as i8));
                }
            }
            22u32 => {
                d0 = {
                    let __t69: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t69)
                };
                d1 = {
                    let __t70: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t70)
                };
                d2 = {
                    let __t71: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t71)
                };
                correct_flag = {
                    let __t72: u32 = pCtrl;
                    let __t73: i32 = d1;
                    (m.call(0x233830, &[rt::sx(__t72), __t73 as i64 as u64], &[]).0 as i32)
                };
                if !((correct_flag ^ d0) != 0) {
                    let _ = {
                        let __t74: u32 = pEmc;
                        let __t75: i32 = d2;
                        (m.call(0x22dca0, &[rt::sx(__t74), __t75 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            23u32 => {
                d0 = {
                    let __t76: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t76)
                };
                d1 = {
                    let __t77: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t77)
                };
                d2 = {
                    let __t78: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t78)
                };
                d3 = {
                    let __t79: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t79)
                };
                let _ = {
                    let __t80: u32 = pCtrl;
                    let __t81: u32 = (fp + 0x20);
                    (m.call(0x2936f0, &[rt::sx(__t80), rt::sx(__t81)], &[]).0 as i32)
                };
                {
                    let __a = (fp + 4);
                    let __v = {
                    let __t82: u32 = pCtrl;
                    (m.call(0x293420, &[rt::sx(__t82)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
                if ({
                    let __t83: u32 = pCtrl;
                    let __t84: u32 = (fp + 0x30);
                    let __t85: u32 = (fp + 8);
                    let __t86: i32 = d1;
                    (m.call(0x234a30, &[rt::sx(__t83), rt::sx(__t84), rt::sx(__t85), __t86 as i64 as u64], &[]).0 as i32)
                } != 0) {
                    if (d2 == 0i32) {
                        if ({
                            let __t87: u32 = 0x526f50u32;
                            let __t88: u32 = (fp + 0x10);
                            let __t89: i32 = m.r_i32((fp + 4));
                            let __t90: u32 = (fp + 0x20);
                            let __t91: i32 = m.r_i32((fp + 8));
                            let __t92: u32 = (fp + 0x30);
                            (m.call(0x297f10, &[rt::sx(__t87), rt::sx(__t88), __t89 as i64 as u64, rt::sx(__t90), __t91 as i64 as u64, rt::sx(__t92)], &[]).0 as i32)
                        } > 0i32) {
                            correct_flag = 1i32;
                        }
                    } else {
                        m.w_i32(pCtrl.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                        if ((m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSharing_class))) != 0) && ({ let __a = (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSharing_class)))).wrapping_add(4); m.r_i8(__a) } != 0)) {
                            m.w_i32(pCtrl.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 1i32);
                            if ({
                                let __t93: u32 = 0x526f50u32;
                                let __t94: u32 = (fp + 0x10);
                                let __t95: i32 = m.r_i32((fp + 4));
                                let __t96: u32 = (fp + 0x20);
                                let __t97: i32 = m.r_i32((fp + 8));
                                let __t98: u32 = (fp + 0x30);
                                (m.call(0x297f10, &[rt::sx(__t93), rt::sx(__t94), __t95 as i64 as u64, rt::sx(__t96), __t97 as i64 as u64, rt::sx(__t98)], &[]).0 as i32)
                            } > 0i32) {
                                correct_flag = 1i32;
                            }
                        }
                    }
                }
                if !((correct_flag ^ d0) != 0) {
                    let _ = {
                        let __t99: u32 = pEmc;
                        let __t100: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t99), __t100 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            24u32 | 25u32 => {
                pack = ({
                    let __t101: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t101)
                } as u32);
                not_flag = (pack & 0xffffu32);
                d4 = {
                    let __t102: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t102)
                };
                d0 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                if ({
                    let __t103: u32 = pCtrl;
                    let __t104: i32 = d0;
                    (m.call(0x292310, &[rt::sx(__t103), __t104 as i64 as u64], &[]).0 as i32)
                } != 0) {
                    correct_flag = 1i32;
                } else {
                    correct_flag = 0i32;
                }
                if (cmd == 25u32) {
                    correct_flag = (correct_flag ^ 1i32);
                }
                if !(((correct_flag as u32) ^ not_flag) != 0) {
                    let _ = {
                        let __t105: u32 = pEmc;
                        let __t106: i32 = d4;
                        (m.call(0x22dca0, &[rt::sx(__t105), __t106 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            26u32 => {
                pack = ({
                    let __t107: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t107)
                } as u32);
                not_flag = (pack & 0xffffu32);
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d2 = {
                    let __t108: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t108)
                };
                d4 = {
                    let __t109: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t109)
                };
                d3 = {
                    let __t110: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t110)
                };
                ival64 = ((d2 as i64).wrapping_shl(32u32) | ((d4 as i64) & 0xffffffffi64));
                if (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target))) != 0) {
                    's1: {
                        match ({ let __a = (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)))).wrapping_add(1 /* classWORK_CORE::mKind */); m.r_u8(__a) } as i32) {
                            0i32 | 1i32 | 2i32 => {
                                pWep = { let __a = ((m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)))).wrapping_add(0x51c)).wrapping_add((d1 as u32).wrapping_mul(4)); m.r_u32(__a) };
                                if (pWep != 0) {
                                    if ((m.r_u64(pWep.wrapping_add(0x4e8)) & 0x3000000000000000u64) == (ival64 as u64)) {
                                        correct_flag = 1i32;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if !(((correct_flag as u32) ^ not_flag) != 0) {
                    let _ = {
                        let __t111: u32 = pEmc;
                        let __t112: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t111), __t112 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            27u32 => {
                pack = ({
                    let __t113: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t113)
                } as u32);
                not_flag = (pack & 0xffffu32);
                d0 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d1 = {
                    let __t114: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t114)
                };
                d2 = {
                    let __t115: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t115)], &[]).0 as i32)
                };
                d3 = {
                    let __t116: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t116)], &[]).0 as i32)
                };
                d4 = {
                    let __t117: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t117)
                };
                d5 = 0i32;
                's1: {
                    match d0 {
                        0i32 => {
                            let _ = {
                                let __t118: u32 = pCtrl;
                                let __t119: u32 = (fp + 0x10);
                                (m.call(0x2936f0, &[rt::sx(__t118), rt::sx(__t119)], &[]).0 as i32)
                            };
                            d5 = 1i32;
                        }
                        1i32 => {
                            if ({
                                let __t120: u32 = pCtrl;
                                let __t121: u32 = (fp + 0x10);
                                let __t122: u32 = (fp + 0);
                                let __t123: i32 = d1;
                                (m.call(0x234a30, &[rt::sx(__t120), rt::sx(__t121), rt::sx(__t122), __t123 as i64 as u64], &[]).0 as i32)
                            } != 0) {
                                if (((m.r_u16(0x4be2e8u32) as i32) == m.r_i32((fp + 0))) || (m.r_i32((fp + 0)) == (-1i32))) {
                                    d5 = 1i32;
                                }
                            }
                        }
                        2i32 => {
                            if (m.r_u32(0x4e6e60u32) != 0) {
                                d5 = 1i32;
                                {
                                    let __t124: u32 = (fp + 0x10);
                                    let __t125: u32 = (m.r_u32(0x4e6e60u32)).wrapping_add(0x90 /* classWORK_CORE::mPos */);
                                    em_control_code_cmd_prog_2376d0__scevu0copyvector(m, __t124, __t125)
                                };
                            }
                        }
                        _ => {}
                    }
                }
                if (d5 != 0) {
                    if (d3 == (-1i32)) {
                        if ({
                            let __t126: u32 = 0x556a10u32;
                            let __t127: u32 = (fp + 0x10);
                            let __t128: i32 = d2;
                            (m.call(0x316db0, &[rt::sx(__t126), rt::sx(__t127), __t128 as i64 as u64], &[]).0 as u32)
                        } != 0) {
                            correct_flag = 1i32;
                        }
                    } else {
                        if ({
                            let __t129: u32 = 0x556a10u32;
                            let __t130: u32 = (fp + 0x10);
                            let __t131: i32 = d2;
                            let __t132: i32 = d3;
                            (m.call(0x316c10, &[rt::sx(__t129), rt::sx(__t130), __t131 as i64 as u64, __t132 as i64 as u64], &[]).0 as u32)
                        } != 0) {
                            correct_flag = 1i32;
                        }
                    }
                }
                if !(((correct_flag as u32) ^ not_flag) != 0) {
                    let _ = {
                        let __t133: u32 = pEmc;
                        let __t134: i32 = d4;
                        (m.call(0x22dca0, &[rt::sx(__t133), __t134 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            28u32 => {
                pack = ({
                    let __t135: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t135)
                } as u32);
                d0 = ((pack & 0xffffu32) as i32);
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d4 = {
                    let __t136: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t136)
                };
                correct_flag = {
                    let __t137: u32 = pCtrl;
                    let __t138: i32 = d0;
                    let __t139: i32 = d1;
                    (m.call(0x292230, &[rt::sx(__t137), __t138 as i64 as u64, __t139 as i64 as u64], &[]).0 as i32)
                };
                if !((correct_flag ^ 0i32) != 0) {
                    let _ = {
                        let __t140: u32 = pEmc;
                        let __t141: i32 = d4;
                        (m.call(0x22dca0, &[rt::sx(__t140), __t141 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            30u32 => {
                pack = ({
                    let __t142: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t142)
                } as u32);
                d0 = ((pack & 0xffffu32) as i32);
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d2 = {
                    let __t143: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t143)
                };
                d3 = {
                    let __t144: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t144)
                };
                if (d2 == (-1i32)) {
                    if ({
                        let __t145: u32 = m.r_u32(0x4e6e60u32);
                        let __t146: i32 = d1;
                        (m.call(0x292100, &[rt::sx(__t145), __t146 as i64 as u64], &[]).0 as i32)
                    } == (-1i32)) {
                        correct_flag = 0i32;
                    } else {
                        correct_flag = 1i32;
                    }
                    d4 = 0i32;
                } else {
                    if (d2 == {
                        let __t147: u32 = m.r_u32(0x4e6e60u32);
                        let __t148: i32 = d1;
                        (m.call(0x292100, &[rt::sx(__t147), __t148 as i64 as u64], &[]).0 as i32)
                    }) {
                        correct_flag = 1i32;
                    } else {
                        correct_flag = 0i32;
                    }
                }
                if !((correct_flag ^ d0) != 0) {
                    let _ = {
                        let __t149: u32 = pEmc;
                        let __t150: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t149), __t150 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            31u32 => {
                pack = ({
                    let __t151: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t151)
                } as u32);
                d0 = ((pack & 0xffffu32) as i32);
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d2 = {
                    let __t152: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t152)
                };
                d3 = {
                    let __t153: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t153)
                };
                if (d2 == (-1i32)) {
                    if ({
                        let __t154: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)));
                        let __t155: i32 = d1;
                        (m.call(0x292100, &[rt::sx(__t154), __t155 as i64 as u64], &[]).0 as i32)
                    } == (-1i32)) {
                        correct_flag = 0i32;
                    } else {
                        correct_flag = 1i32;
                    }
                    d4 = 0i32;
                } else {
                    if (d2 == {
                        let __t156: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)));
                        let __t157: i32 = d1;
                        (m.call(0x292100, &[rt::sx(__t156), __t157 as i64 as u64], &[]).0 as i32)
                    }) {
                        correct_flag = 1i32;
                    } else {
                        correct_flag = 0i32;
                    }
                }
                if !((correct_flag ^ d0) != 0) {
                    let _ = {
                        let __t158: u32 = pEmc;
                        let __t159: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t158), __t159 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            48u32 => {
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSight_rad));
                    let __v = Ps2F32::from_i32({
                    let __t160: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t160)
                } as i32);
                    m.w_f32(__a, __v);
                }
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSight_ang_y));
                    let __v = ({
                    let __t161: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t161)
                } as i16);
                    m.w_i16(__a, __v);
                }
            }
            49u32 => {
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mHearing_rad));
                    let __v = Ps2F32::from_i32({
                    let __t162: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t162)
                } as i32);
                    m.w_f32(__a, __v);
                }
            }
            50u32 => {
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lost_time));
                    let __v = ({
                    let __t163: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t163)
                } as i16);
                    m.w_i16(__a, __v);
                }
            }
            51u32 => {
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mNear_dist_range));
                    let __v = Ps2F32::from_i32({
                    let __t164: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t164)
                } as i32);
                    m.w_f32(__a, __v);
                }
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mFar_dist_range));
                    let __v = Ps2F32::from_i32({
                    let __t165: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t165)
                } as i32);
                    m.w_f32(__a, __v);
                }
            }
            80u32 => {
                d0 = {
                    let __t166: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t166)
                };
                pObj = {
                    let __t167: u32 = pCtrl;
                    let __t168: i32 = d0;
                    (m.call(0x28fad0, &[rt::sx(__t167), __t168 as i64 as u64], &[]).0 as u32)
                };
                if (pObj != 0) {
                    {
                        let __t169 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                        {
                            let __a = __t169;
                            let __v = (((m.r_u16(__t169) as i32) | 1i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    {
                        let __t170 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                        {
                            let __a = __t170;
                            let __v = (((m.r_u16(__t170) as i32) | 1i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)), pObj);
                    if (((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 1i32) != 0) {
                        {
                            let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lost_check_timer));
                            let __v = m.r_i16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lost_time)));
                            m.w_i16(__a, __v);
                        }
                        m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCharacter_target_sight_flag)), 1i8);
                    }
                    if ({
                        let __t171: u32 = pObj;
                        (m.call(0x1b3610, &[rt::sx(__t171)], &[]).0 as i32)
                    } != 0) {
                        m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCharacter_target_sight_flag)), 0i8);
                    }
                    if (d0 != 0i32) {
                        d4 = 0i32;
                    } else {
                        {
                            let __t172: u32 = 0x4e7ce0u32;
                            let __t173: i32 = 1i32;
                            {
                            let _ = m.call(0x1d3d80, &[rt::sx(__t172), __t173 as i64 as u64], &[]);
                        }
                        };
                    }
                } else {
                    m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCharacter_target_sight_flag)), 0i8);
                }
            }
            81u32 => {
                d0 = {
                    let __t174: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t174)
                };
                {
                    let __t175 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mLost_mask_group_bit));
                    {
                        let __a = __t175;
                        let __v = (((m.r_i8(__t175) as i32) | ((1i32.wrapping_shl((d0 as u32)) as i8) as i32)) as i8);
                        m.w_i8(__a, __v);
                    }
                }
            }
            82u32 => {
                pack = ({
                    let __t176: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t176)
                } as u32);
                d1 = ((pack & 0xffffu32) as i32);
                d0 = ((pack & 0xffffu32) as i32);
                d2 = {
                    let __t177: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t177)
                };
                {
                    let __t178: u32 = pCtrl;
                    let __t179: i32 = d0;
                    let __t180: i32 = d1;
                    let __t182: Ps2F32 = {
                    let __t181: i32 = d2;
                    em_control_code_cmd_prog_2376d0__vu0inttofloat(m, __t181)
                };
                    {
                    let _ = m.call(0x291400, &[rt::sx(__t178), __t179 as i64 as u64, __t180 as i64 as u64], &[__t182]);
                }
                };
            }
            83u32 => {
                {
                    let __t183: u32 = pCtrl;
                    {
                    let _ = m.call(0x291370, &[rt::sx(__t183)], &[]);
                }
                };
            }
            84u32 => {
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                    let __v = {
                    let __t184: u32 = pCtrl;
                    (m.call(0x290f40, &[rt::sx(__t184)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            85u32 => {
                d0 = {
                    let __t185: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t185)
                };
                d1 = {
                    let __t186: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t186)], &[]).0 as i32)
                };
                d2 = {
                    let __t187: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t187)], &[]).0 as i32)
                };
                d3 = {
                    let __t188: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t188)], &[]).0 as i32)
                };
                d4 = {
                    let __t189: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t189)], &[]).0 as i32)
                };
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                    let __v = {
                    let __t195: u32 = m.r_u32(0x4b0d68u32.wrapping_add((d0 as u32).wrapping_mul(4)));
                    let __t190: u32 = pCtrl;
                    let __t191: i32 = d1;
                    let __t192: i32 = d2;
                    let __t193: i32 = d3;
                    let __t194: i32 = d4;
                    (m.call_through(__t195, &[rt::sx(__t190), __t191 as i64 as u64, __t192 as i64 as u64, __t193 as i64 as u64, __t194 as i64 as u64], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            86u32 => {
                d0 = {
                    let __t196: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t196)
                };
                d1 = {
                    let __t197: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t197)], &[]).0 as i32)
                };
                d2 = {
                    let __t198: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t198)], &[]).0 as i32)
                };
                d3 = {
                    let __t199: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t199)], &[]).0 as i32)
                };
                d4 = {
                    let __t200: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t200)], &[]).0 as i32)
                };
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                    let __v = {
                    let __t206: u32 = m.r_u32(0x458790u32.wrapping_add((d0 as u32).wrapping_mul(4)));
                    let __t201: u32 = pCtrl;
                    let __t202: i32 = d1;
                    let __t203: i32 = d2;
                    let __t204: i32 = d3;
                    let __t205: i32 = d4;
                    (m.call_through(__t206, &[rt::sx(__t201), __t202 as i64 as u64, __t203 as i64 as u64, __t204 as i64 as u64, __t205 as i64 as u64], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            87u32 => {
                d0 = {
                    let __t207: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t207)], &[]).0 as i32)
                };
                d1 = {
                    let __t208: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t208)], &[]).0 as i32)
                };
                {
                    let __t209: u32 = pEmc;
                    let __t210: i32 = d0;
                    let __t211: i32 = d1;
                    {
                    let _ = m.call(0x22da10, &[rt::sx(__t209), __t210 as i64 as u64, __t211 as i64 as u64], &[]);
                }
                };
                if (((m.r_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCtrl_env_type))) as i32) == 1i32) && (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class))) != 0)) {
                    {
                        let __a = (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)))).wrapping_add(0x78b);
                        let __v = 1i8;
                        m.w_i8(__a, __v);
                    }
                }
            }
            88u32 => {
                d0 = {
                    let __t212: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t212)
                };
                d1 = {
                    let __t213: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t213)], &[]).0 as i32)
                };
                pChr = {
                    let __t214: u32 = pCtrl;
                    let __t215: i32 = d0;
                    (m.call(0x234980, &[rt::sx(__t214), __t215 as i64 as u64], &[]).0 as u32)
                };
                if (pChr != 0) {
                    {
                        let __t216: u32 = pCtrl;
                        let __t217: u32 = pChr;
                        let __t218: i32 = d1;
                        {
                        let _ = m.call(0x2913c0, &[rt::sx(__t216), rt::sx(__t217), __t218 as i64 as u64], &[]);
                    }
                    };
                }
            }
            89u32 => {
                d0 = {
                    let __t219: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t219)
                };
                d1 = {
                    let __t220: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t220)], &[]).0 as i32)
                };
                d2 = {
                    let __t221: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t221)], &[]).0 as i32)
                };
                d3 = {
                    let __t222: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t222)
                };
                's1: {
                    match d0 {
                        0i32 => {
                            pChr = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                        }
                        _ => {
                            pChr = {
                                let __t223: u32 = pCtrl;
                                let __t224: i32 = d0;
                                (m.call(0x234980, &[rt::sx(__t223), __t224 as i64 as u64], &[]).0 as u32)
                            };
                        }
                    }
                }
                if (d3 != 0) {
                    pIndicator = {
                        let __t225: u32 = 0x556a10u32;
                        let __t226: i32 = d1;
                        let __t227: i32 = d2;
                        let __t228: i32 = d3;
                        (m.call(0x316760, &[rt::sx(__t225), __t226 as i64 as u64, __t227 as i64 as u64, __t228 as i64 as u64], &[]).0 as u32)
                    };
                } else {
                    pIndicator = {
                        let __t229: u32 = 0x556a10u32;
                        let __t230: i32 = d1;
                        let __t231: i32 = d2;
                        (m.call(0x3168c0, &[rt::sx(__t229), __t230 as i64 as u64, __t231 as i64 as u64], &[]).0 as u32)
                    };
                }
                if (((m.r_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCtrl_env_type))) as i32) == 1i32) && (pIndicator != 0)) {
                    m.w_u32(pIndicator.wrapping_add(off!(EMPLOT_INDICATE_AREA_WORK, pChar)), pChr);
                    m.w_i32(pCtrl.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 1i32);
                } else {
                    m.w_i32(pCtrl.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                }
            }
            90u32 => {
                d0 = {
                    let __t232: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t232)
                };
                d1 = {
                    let __t233: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t233)], &[]).0 as i32)
                };
                d2 = {
                    let __t234: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t234)], &[]).0 as i32)
                };
                's1: {
                    match d0 {
                        0i32 => {
                            pChr = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                        }
                        _ => {
                            pChr = {
                                let __t235: u32 = pCtrl;
                                let __t236: i32 = d0;
                                (m.call(0x234980, &[rt::sx(__t235), __t236 as i64 as u64], &[]).0 as u32)
                            };
                        }
                    }
                }
                {
                    let __t237: u32 = 0x556a10u32;
                    let __t238: i32 = d1;
                    let __t239: i32 = d2;
                    let __t240: u32 = pChr;
                    {
                    let _ = m.call(0x3166f0, &[rt::sx(__t237), __t238 as i64 as u64, __t239 as i64 as u64, rt::sx(__t240)], &[]);
                }
                };
            }
            91u32 => {
                {
                    d0 = {
                        let __t241: u32 = pEmc;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t241)
                    };
                    let _ = {
                        let __t242: u32 = pCtrl;
                        let __t243: i32 = d0;
                        (m.call(0x292030, &[rt::sx(__t242), __t243 as i64 as u64], &[]).0 as i32)
                    };
                }
            }
            92u32 => {
                d0 = {
                    let __t244: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t244)
                };
                {
                    let __t245 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mMeasure_sys_flag));
                    {
                        let __a = __t245;
                        let __v = (m.r_u32(__t245) | ((d0 as u16) as u32));
                        m.w_u32(__a, __v);
                    }
                }
            }
            93u32 => {
                d0 = {
                    let __t246: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t246)
                };
                {
                    let __t247 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mMeasure_sys_flag));
                    {
                        let __a = __t247;
                        let __v = (m.r_u32(__t247) & (!((d0 as u16) as i32) as u32));
                        m.w_u32(__a, __v);
                    }
                }
            }
            109u32 => {
                {
                    d0 = {
                        let __t248: u32 = pEmc;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t248)
                    };
                    d1 = {
                        let __t249: u32 = pEmc;
                        (m.call(0x22d5c0, &[rt::sx(__t249)], &[]).0 as i32)
                    };
                    d3 = {
                        let __t250: u32 = pEmc;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t250)
                    };
                }
                d4 = {
                    let __t251: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t251)
                };
                d5 = {
                    let __t252: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t252)
                };
                ival64 = ((d4 as i64).wrapping_shl(32u32) | ((d5 as i64) & 0xffffffffi64));
                {
                    let __t253 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                    {
                        let __a = __t253;
                        let __v = (((m.r_u16(__t253) as i32) & (-513i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                {
                    let __t254 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                    {
                        let __a = __t254;
                        let __v = (((m.r_u16(__t254) as i32) & (-513i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                if (d1 < 0i32) {
                    pObj = {
                        let __t255: u32 = pCtrl;
                        let __t256: i32 = d3;
                        let __t257: u64 = (ival64 as u64);
                        (m.call(0x2903a0, &[rt::sx(__t255), __t256 as i64 as u64, __t257 as u64], &[]).0 as u32)
                    };
                } else {
                    pObj = {
                        let __t258: u32 = pCtrl;
                        let __t260: Ps2F32 = {
                        let __t259: i32 = d1;
                        em_control_code_cmd_prog_2376d0__vu0inttofloat(m, __t259)
                    };
                        let __t261: i32 = d3;
                        let __t262: u64 = (ival64 as u64);
                        (m.call(0x290350, &[rt::sx(__t258), __t261 as i64 as u64, __t262 as u64], &[__t260]).0 as u32)
                    };
                }
                if (pObj != 0) {
                    {
                        let __t263 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t263;
                            let __v = (((m.r_u16(__t263) as i32) | 0x200i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 0x200i32) != 0)) {
                        {
                            let __t264 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t264;
                                let __v = (((m.r_u16(__t264) as i32) | 0x200i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpOm_target)), pObj);
                        if (d0 != 0) {
                            {
                                let __t265 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t265;
                                    let __v = (((m.r_u16(__t265) as i32) | 0x200i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            110u32 => {
                {
                    d0 = {
                        let __t266: u32 = pEmc;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t266)
                    };
                    d1 = {
                        let __t267: u32 = pEmc;
                        (m.call(0x22d5c0, &[rt::sx(__t267)], &[]).0 as i32)
                    };
                    {
                        let __a = (fp + 0);
                        let __v = {
                        let __t268: u32 = pEmc;
                        (m.call(0x22d5c0, &[rt::sx(__t268)], &[]).0 as i32)
                    };
                        m.w_i32(__a, __v);
                    }
                }
                pack = ({
                    let __t269: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t269)
                } as u32);
                d2 = (((pack & 0xffffu32) as i16) as i32);
                d3 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d4 = {
                    let __t270: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t270)
                };
                d5 = {
                    let __t271: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t271)
                };
                ival64 = ((d4 as i64).wrapping_shl(32u32) | ((d5 as i64) & 0xffffffffi64));
                {
                    let __t272 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                    {
                        let __a = __t272;
                        let __v = (((m.r_u16(__t272) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                {
                    let __t273 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                    {
                        let __a = __t273;
                        let __v = (((m.r_u16(__t273) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                pObj = {
                    let __t274: u32 = pCtrl;
                    let __t275: i32 = d1;
                    let __t276: i32 = m.r_i32((fp + 0));
                    let __t277: i16 = (d2 as i16);
                    let __t278: i32 = d3;
                    let __t279: u64 = (ival64 as u64);
                    (m.call(0x2909d0, &[rt::sx(__t274), __t275 as i64 as u64, __t276 as i64 as u64, __t277 as i64 as u64, __t278 as i64 as u64, __t279 as u64], &[]).0 as u32)
                };
                if (pObj != 0) {
                    {
                        let __t280 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t280;
                            let __v = (((m.r_u16(__t280) as i32) | 0x100i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 0x100i32) != 0)) {
                        {
                            let __t281 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t281;
                                let __v = (((m.r_u16(__t281) as i32) | 0x100i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)), pObj);
                        if (d0 != 0) {
                            {
                                let __t282 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t282;
                                    let __v = (((m.r_u16(__t282) as i32) | 0x100i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            111u32 => {
                d0 = {
                    let __t283: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t283)
                };
                d1 = {
                    let __t284: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t284)], &[]).0 as i32)
                };
                d7 = {
                    let __t285: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t285)], &[]).0 as i32)
                };
                d3 = {
                    let __t286: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t286)
                };
                d4 = {
                    let __t287: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t287)
                };
                ival64 = ((d3 as i64).wrapping_shl(32u32) | ((d4 as i64) & 0xffffffffi64));
                d2 = {
                    let __t288: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t288)
                };
                d5 = {
                    let __t289: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t289)
                };
                {
                    let __a = (fp + 0);
                    let __v = {
                    let __t290: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t290)
                };
                    m.w_i32(__a, __v);
                }
                ival64_1 = ((d5 as i64).wrapping_shl(32u32) | ((m.r_i32((fp + 0)) as i64) & 0xffffffffi64));
                pWep = {
                    let __t291: u32 = pCtrl;
                    let __t292: i32 = d1;
                    let __t293: i32 = d7;
                    let __t294: u64 = (ival64 as u64);
                    let __t295: i32 = d2;
                    let __t296: u64 = (ival64_1 as u64);
                    (m.call(0x290440, &[rt::sx(__t291), __t292 as i64 as u64, __t293 as i64 as u64, __t294 as u64, __t295 as i64 as u64, __t296 as u64], &[]).0 as u32)
                };
                if (pWep != 0) {
                    {
                        let __t297 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t297;
                            let __v = (((m.r_u16(__t297) as i32) | 2i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 2i32) != 0)) {
                        {
                            let __t298 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t298;
                                let __v = (((m.r_u16(__t298) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpWeapon_target)), pWep);
                        if (d0 != 0) {
                            {
                                let __t299 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t299;
                                    let __v = (((m.r_u16(__t299) as i32) | 2i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            112u32 => {
                d0 = {
                    let __t300: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t300)
                };
                {
                    let __t301: u32 = pCtrl;
                    let __t302: i32 = d0;
                    em_control_code_cmd_prog_2376d0__target_lock_set(m, __t301, __t302)
                };
            }
            113u32 => {
                d0 = {
                    let __t303: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t303)
                };
                {
                    let __t304: u32 = pCtrl;
                    let __t305: i32 = d0;
                    {
                    let _ = m.call(0x235180, &[rt::sx(__t304), __t305 as i64 as u64], &[]);
                }
                };
            }
            114u32 => {
                d0 = {
                    let __t306: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t306)
                };
                d1 = {
                    let __t307: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t307)
                };
                d2 = {
                    let __t308: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t308)
                };
                if (((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag))) as i32) & d1) != 0) {
                    correct_flag = 1i32;
                } else {
                    correct_flag = 0i32;
                }
                correct_flag = (correct_flag ^ d0);
                if !(correct_flag != 0) {
                    let _ = {
                        let __t309: u32 = pEmc;
                        let __t310: i32 = d2;
                        (m.call(0x22dca0, &[rt::sx(__t309), __t310 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            115u32 => {
                d0 = {
                    let __t311: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t311)
                };
                d1 = {
                    let __t312: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t312)
                };
                {
                    d2 = {
                        let __t313: u32 = pEmc;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t313)
                    };
                }
                d3 = ((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & d1);
                d3 = (d3 & {
                    let __t314: u32 = pCtrl;
                    (m.call(0x235100, &[rt::sx(__t314)], &[]).0 as i32)
                });
                {
                    stop_flag = (if (d3 != 0) { 1i32 } else { 0i32 });
                }
                correct_flag = (d0 ^ stop_flag);
                if !(correct_flag != 0) {
                    let _ = {
                        let __t315: u32 = pEmc;
                        let __t316: i32 = d2;
                        (m.call(0x22dca0, &[rt::sx(__t315), __t316 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            116u32 => {
                d0 = {
                    let __t317: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t317)
                };
                d1 = {
                    let __t318: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t318)
                };
                d2 = {
                    let __t319: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t319)
                };
                if (((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lost_flag))) as i32) & d1) != 0) {
                    correct_flag = 1i32;
                } else {
                    correct_flag = 0i32;
                }
                correct_flag = (correct_flag ^ d0);
                if !(correct_flag != 0) {
                    let _ = {
                        let __t320: u32 = pEmc;
                        let __t321: i32 = d2;
                        (m.call(0x22dca0, &[rt::sx(__t320), __t321 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            117u32 => {
                d0 = {
                    let __t322: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t322)
                };
                d1 = {
                    let __t323: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t323)], &[]).0 as i32)
                };
                pack = ({
                    let __t324: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t324)
                } as u32);
                d2 = (((pack & 0xffffu32) as i16) as i32);
                d4 = {
                    let __t325: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t325)
                };
                d5 = {
                    let __t326: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t326)
                };
                d3 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                ival64 = ((d4 as i64).wrapping_shl(32u32) | ((d5 as i64) & 0xffffffffi64));
                {
                    let __t327 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                    {
                        let __a = __t327;
                        let __v = (((m.r_u16(__t327) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                {
                    let __t328 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                    {
                        let __a = __t328;
                        let __v = (((m.r_u16(__t328) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                if (d1 < 0i32) {
                    pObj = {
                        let __t329: u32 = pCtrl;
                        let __t330: i32 = d2;
                        let __t331: i32 = d3;
                        let __t332: u64 = (ival64 as u64);
                        (m.call(0x290c50, &[rt::sx(__t329), __t330 as i64 as u64, __t331 as i64 as u64, __t332 as u64], &[]).0 as u32)
                    };
                } else {
                    pObj = {
                        let __t333: u32 = pCtrl;
                        let __t335: Ps2F32 = {
                        let __t334: i32 = d1;
                        em_control_code_cmd_prog_2376d0__vu0inttofloat(m, __t334)
                    };
                        let __t336: i32 = d2;
                        let __t337: i32 = d3;
                        let __t338: u64 = (ival64 as u64);
                        (m.call(0x290ae0, &[rt::sx(__t333), __t336 as i64 as u64, __t337 as i64 as u64, __t338 as u64], &[__t335]).0 as u32)
                    };
                }
                if (pObj != 0) {
                    {
                        let __t339 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t339;
                            let __v = (((m.r_u16(__t339) as i32) | 0x100i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 0x100i32) != 0)) {
                        {
                            let __t340 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t340;
                                let __v = (((m.r_u16(__t340) as i32) | 0x100i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)), pObj);
                        if (d0 != 0) {
                            {
                                let __t341 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t341;
                                    let __v = (((m.r_u16(__t341) as i32) | 0x100i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            118u32 => {
                pack = ({
                    let __t342: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t342)
                } as u32);
                d0 = ((pack & 0xffffu32) as i32);
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d2 = {
                    let __t343: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t343)
                };
                {
                    {
                        let __t344 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t344;
                            let __v = (((m.r_u16(__t344) as i32) & (-257i32)) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                }
                {
                    let __t345 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                    {
                        let __a = __t345;
                        let __v = (((m.r_u16(__t345) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                pObj = {
                    let __t346: u32 = pCtrl;
                    let __t347: i32 = d0;
                    let __t348: i32 = d2;
                    (m.call(0x2905e0, &[rt::sx(__t346), __t347 as i64 as u64, __t348 as i64 as u64], &[]).0 as u32)
                };
                if (pObj != 0) {
                    {
                        let __t349 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t349;
                            let __v = (((m.r_u16(__t349) as i32) | 0x100i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d1 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag))) as i32) & 0x100i32) != 0)) {
                        {
                            let __t350 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t350;
                                let __v = (((m.r_u16(__t350) as i32) | 0x100i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)), pObj);
                        if (d1 != 0) {
                            {
                                let __t351 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t351;
                                    let __v = (((m.r_u16(__t351) as i32) | 0x100i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            119u32 => {
                if !(m.r_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSight_char_search_flag))) != 0) {
                    {
                        let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSight_char_num));
                        let __v = ({
                        let __t352: u32 = pCtrl;
                        (m.call(0x290e40, &[rt::sx(__t352)], &[]).0 as i32)
                    } as i8);
                        m.w_i8(__a, __v);
                    }
                    m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSight_char_search_flag)), 1i8);
                }
            }
            120u32 => {
                d0 = {
                    let __t353: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t353)
                };
                d1 = {
                    let __t354: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t354)], &[]).0 as i32)
                };
                d3 = {
                    let __t355: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t355)
                };
                d4 = {
                    let __t356: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t356)
                };
                ival64 = ((d3 as i64).wrapping_shl(32u32) | ((d4 as i64) & 0xffffffffi64));
                d2 = {
                    let __t357: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t357)
                };
                d5 = {
                    let __t358: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t358)
                };
                {
                    let __a = (fp + 0);
                    let __v = {
                    let __t359: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t359)
                };
                    m.w_i32(__a, __v);
                }
                ival64_1 = ((d5 as i64).wrapping_shl(32u32) | ((m.r_i32((fp + 0)) as i64) & 0xffffffffi64));
                if (d1 < 0i32) {
                    pWep = {
                        let __t360: u32 = pCtrl;
                        let __t361: u64 = (ival64 as u64);
                        let __t362: i32 = d2;
                        let __t363: u64 = (ival64_1 as u64);
                        (m.call(0x290500, &[rt::sx(__t360), __t361 as u64, __t362 as i64 as u64, __t363 as u64], &[]).0 as u32)
                    };
                } else {
                    pWep = {
                        let __t364: u32 = pCtrl;
                        let __t366: Ps2F32 = {
                        let __t365: i32 = d1;
                        em_control_code_cmd_prog_2376d0__vu0inttofloat(m, __t365)
                    };
                        let __t367: u64 = (ival64 as u64);
                        let __t368: i32 = d2;
                        let __t369: u64 = (ival64_1 as u64);
                        (m.call(0x2904a0, &[rt::sx(__t364), __t367 as u64, __t368 as i64 as u64, __t369 as u64], &[__t366]).0 as u32)
                    };
                }
                if (pWep != 0) {
                    {
                        let __t370 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t370;
                            let __v = (((m.r_u16(__t370) as i32) | 2i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 2i32) != 0)) {
                        {
                            let __t371 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t371;
                                let __v = (((m.r_u16(__t371) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpWeapon_target)), pWep);
                        if (d0 != 0) {
                            {
                                let __t372 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t372;
                                    let __v = (((m.r_u16(__t372) as i32) | 2i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            121u32 => {
                d0 = {
                    let __t373: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t373)
                };
                if ({
                    let __t374: u32 = pCtrl;
                    let __t375: u32 = (fp + 0x20);
                    (m.call(0x28fdd0, &[rt::sx(__t374), rt::sx(__t375)], &[]).0 as i32)
                } != 0) {
                    {
                        let __t376 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t376;
                            let __v = (((m.r_u16(__t376) as i32) | 32i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 32i32) != 0)) {
                        {
                            let __t377 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t377;
                                let __v = (((m.r_u16(__t377) as i32) | 32i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        {
                            let __t378: u32 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSound_target));
                            let __t379: u32 = (fp + 0x20);
                            em_control_code_cmd_prog_2376d0__scevu0copyvector(m, __t378, __t379)
                        };
                        if (d0 != 0) {
                            {
                                let __t380 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t380;
                                    let __v = (((m.r_u16(__t380) as i32) | 32i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            122u32 => {
                d0 = {
                    let __t381: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t381)
                };
                d1 = {
                    let __t382: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t382)
                };
                d2 = {
                    let __t383: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t383)
                };
                if (((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag))) as i32) & d1) != 0) {
                    correct_flag = 1i32;
                } else {
                    correct_flag = 0i32;
                }
                correct_flag = (correct_flag ^ d0);
                if !(correct_flag != 0) {
                    let _ = {
                        let __t384: u32 = pEmc;
                        let __t385: i32 = d2;
                        (m.call(0x22dca0, &[rt::sx(__t384), __t385 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            123u32 => {
                d0 = {
                    let __t386: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t386)
                };
                d1 = {
                    let __t387: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t387)
                };
                d2 = {
                    let __t388: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t388)
                };
                's1: {
                    match d0 {
                        1i32 => {
                            {
                                pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)));
                            }
                        }
                        2i32 => {
                            pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpWeapon_target)));
                        }
                        64i32 => {
                            pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCarry_target)));
                        }
                        4i32 => {
                            pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpDamage_target)));
                        }
                        8i32 => {
                            pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpTouch_target)));
                        }
                        128i32 => {
                            pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCall_target)));
                        }
                        256i32 => {
                            pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)));
                        }
                        512i32 => {
                            pWcore = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpOm_target)));
                        }
                        _ => {
                            pWcore = 0x0u32;
                        }
                    }
                }
                if (pWcore != 0) {
                    if (((d2 & 1i32) != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & d1) != 0)) {
                        's1: {
                            match d1 {
                                1i32 => {
                                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCharacter_target)), pWcore);
                                    {
                                        let __t389 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                        {
                                            let __a = __t389;
                                            let __v = (((m.r_u16(__t389) as i32) | 1i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                                2i32 => {
                                    {
                                        {
                                            m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpWeapon_target)), pWcore);
                                        }
                                        {
                                            let __t390 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                            {
                                                let __a = __t390;
                                                let __v = (((m.r_u16(__t390) as i32) | 2i32) as u16);
                                                m.w_u16(__a, __v);
                                            }
                                        }
                                    }
                                }
                                64i32 => {
                                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCarry_target)), pWcore);
                                    {
                                        let __t391 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                        {
                                            let __a = __t391;
                                            let __v = (((m.r_u16(__t391) as i32) | 64i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                                4i32 => {
                                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpDamage_target)), pWcore);
                                    {
                                        let __t392 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                        {
                                            let __a = __t392;
                                            let __v = (((m.r_u16(__t392) as i32) | 4i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                                8i32 => {
                                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpTouch_target)), pWcore);
                                    {
                                        let __t393 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                        {
                                            let __a = __t393;
                                            let __v = (((m.r_u16(__t393) as i32) | 8i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                                128i32 => {
                                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCall_target)), pWcore);
                                    {
                                        let __t394 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                        {
                                            let __a = __t394;
                                            let __v = (((m.r_u16(__t394) as i32) | 128i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                                256i32 => {
                                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)), pWcore);
                                    {
                                        let __t395 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                        {
                                            let __a = __t395;
                                            let __v = (((m.r_u16(__t395) as i32) | 0x100i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                                512i32 => {
                                    m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpOm_target)), pWcore);
                                    {
                                        let __t396 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                        {
                                            let __a = __t396;
                                            let __v = (((m.r_u16(__t396) as i32) | 0x200i32) as u16);
                                            m.w_u16(__a, __v);
                                        }
                                    }
                                }
                                16i32 => {
                                    if (pWcore != 0) {
                                        {
                                            let __t397: u32 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mDamage_pos_target));
                                            let __t398: u32 = pWcore.wrapping_add(0x90 /* classWORK_CORE::mPos */);
                                            em_control_code_cmd_prog_2376d0__scevu0copyvector(m, __t397, __t398)
                                        };
                                        {
                                            let __t399 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                            {
                                                let __a = __t399;
                                                let __v = (((m.r_u16(__t399) as i32) | 16i32) as u16);
                                                m.w_u16(__a, __v);
                                            }
                                        }
                                    }
                                }
                                32i32 => {
                                    if (pWcore != 0) {
                                        {
                                            let __t400: u32 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mSound_target));
                                            let __t401: u32 = pWcore.wrapping_add(0x90 /* classWORK_CORE::mPos */);
                                            em_control_code_cmd_prog_2376d0__scevu0copyvector(m, __t400, __t401)
                                        };
                                        {
                                            let __t402 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                            {
                                                let __a = __t402;
                                                let __v = (((m.r_u16(__t402) as i32) | 32i32) as u16);
                                                m.w_u16(__a, __v);
                                            }
                                        }
                                    }
                                }
                                _ => {
                                    pWcore = 0x0u32;
                                }
                            }
                        }
                        if (((d2 & 2i32) != 0) && (pWcore != 0)) {
                            {
                                let __t403: u32 = pCtrl;
                                let __t404: i32 = d1;
                                em_control_code_cmd_prog_2376d0__target_lock_set(m, __t403, __t404)
                            };
                        }
                    }
                }
            }
            124u32 => {
                d0 = {
                    let __t405: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t405)
                };
                d2 = {
                    let __t406: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t406)], &[]).0 as i32)
                };
                if (d2 < 0i32) {
                    pWep = {
                        let __t407: u32 = pCtrl;
                        (m.call(0x290260, &[rt::sx(__t407)], &[]).0 as u32)
                    };
                } else {
                    pWep = {
                        let __t408: u32 = pCtrl;
                        let __t410: Ps2F32 = {
                        let __t409: i32 = d2;
                        em_control_code_cmd_prog_2376d0__vu0inttofloat(m, __t409)
                    };
                        (m.call(0x290190, &[rt::sx(__t408)], &[__t410]).0 as u32)
                    };
                }
                if (pWep != 0) {
                    {
                        let __t411 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t411;
                            let __v = (((m.r_u16(__t411) as i32) | 64i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 64i32) != 0)) {
                        {
                            let __t412 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t412;
                                let __v = (((m.r_u16(__t412) as i32) | 64i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCarry_target)), pWep);
                        if (d0 != 0) {
                            {
                                let __t413 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t413;
                                    let __v = (((m.r_u16(__t413) as i32) | 64i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            125u32 => {
                pack = ({
                    let __t414: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t414)
                } as u32);
                d0 = (((pack & 255u32) as i8) as i32);
                d1 = ((pack.wrapping_shr(8u32) & 255u32) as i32);
                d2 = ((pack.wrapping_shr(16u32) & 255u32) as i32);
                d3 = {
                    let __t415: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t415)
                };
                if (d0 < 0i32) {
                    's1: {
                        match (m.r_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCtrl_env_type))) as i32) {
                            0i32 => {
                                d0 = ({ let __a = (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)))).wrapping_add(0x84); m.r_u8(__a) } as i32);
                            }
                            1i32 => {
                                d0 = ({ let __a = (m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)))).wrapping_add(0x450); m.r_u8(__a) } as i32);
                            }
                            _ => {}
                        }
                    }
                }
                correct_flag = {
                    let __t416: u32 = 0x4e7ce0u32;
                    let __t417: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                    let __t418: i32 = d0;
                    let __t419: u32 = (1i32.wrapping_shl((d1 as u32)) as u32);
                    let __t420: i32 = d2;
                    (m.call(0x1d3a40, &[rt::sx(__t416), rt::sx(__t417), __t418 as i64 as u64, rt::sx(__t419), __t420 as i64 as u64], &[]).0 as i32)
                };
                if !((correct_flag ^ 0i32) != 0) {
                    let _ = {
                        let __t421: u32 = pEmc;
                        let __t422: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t421), __t422 as i64 as u64], &[]).0 as u32)
                    };
                }
            }
            126u32 => {
                pack = ({
                    let __t423: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t423)
                } as u32);
                d0 = ((pack & 0xffffu32) as i32);
                d1 = ((pack.wrapping_shr(16u32) & 0xffffu32) as i32);
                d2 = {
                    let __t424: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t424)], &[]).0 as i32)
                };
                {
                    let __t425 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                    {
                        let __a = __t425;
                        let __v = (((m.r_u16(__t425) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                {
                    let __t426 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                    {
                        let __a = __t426;
                        let __v = (((m.r_u16(__t426) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                if (d2 < 0i32) {
                    pObj = {
                        let __t427: u32 = pCtrl;
                        let __t428: i32 = d1;
                        (m.call(0x28fc50, &[rt::sx(__t427), __t428 as i64 as u64], &[]).0 as u32)
                    };
                } else {
                    pObj = {
                        let __t429: u32 = pCtrl;
                        let __t430: i32 = d1;
                        let __t432: Ps2F32 = {
                        let __t431: i32 = d2;
                        em_control_code_cmd_prog_2376d0__vu0inttofloat(m, __t431)
                    };
                        (m.call(0x28fba0, &[rt::sx(__t429), __t430 as i64 as u64], &[__t432]).0 as u32)
                    };
                }
                if (pObj != 0) {
                    {
                        let __t433 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t433;
                            let __v = (((m.r_u16(__t433) as i32) | 0x100i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 0x100i32) != 0)) {
                        {
                            let __t434 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t434;
                                let __v = (((m.r_u16(__t434) as i32) | 0x100i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)), pObj);
                        if (d0 != 0) {
                            {
                                let __t435 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t435;
                                    let __v = (((m.r_u16(__t435) as i32) | 0x100i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            127u32 => {
                d0 = {
                    let __t436: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t436)
                };
                d1 = {
                    let __t437: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t437)], &[]).0 as i32)
                };
                d2 = {
                    let __t438: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t438)], &[]).0 as i32)
                };
                {
                    let __t439 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                    {
                        let __a = __t439;
                        let __v = (((m.r_u16(__t439) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                {
                    let __t440 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                    {
                        let __a = __t440;
                        let __v = (((m.r_u16(__t440) as i32) & (-257i32)) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                if (d1 < 0i32) {
                    pObj = {
                        let __t441: u32 = pCtrl;
                        let __t442: i32 = d2;
                        (m.call(0x290780, &[rt::sx(__t441), __t442 as i64 as u64], &[]).0 as u32)
                    };
                } else {
                    pObj = 0x0u32;
                }
                if (pObj != 0) {
                    {
                        let __t443 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t443;
                            let __v = (((m.r_u16(__t443) as i32) | 0x100i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if ((d0 != 0) || !(((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 0x100i32) != 0)) {
                        {
                            let __t444 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                            {
                                let __a = __t444;
                                let __v = (((m.r_u16(__t444) as i32) | 0x100i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                        m.w_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpSight_target)), pObj);
                        if (d0 != 0) {
                            {
                                let __t445 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
                                {
                                    let __a = __t445;
                                    let __v = (((m.r_u16(__t445) as i32) | 0x100i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            144u32 => {
                d0 = {
                    let __t446: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t446)
                };
                m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, be_flag)), 1i8);
                pack = ({
                    let __t447: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t447)
                } as u32);
                m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, group)), (pack as u8));
                m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, id)), (pack.wrapping_shr(8u32) as u8));
                m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, type_)), (pack.wrapping_shr(16u32) as u8));
                m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, kind)), (pack.wrapping_shr(24u32) as u8));
                {
                    let __a = pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, ctrl_type));
                    let __v = {
                    let __t448: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t448)
                };
                    m.w_i32(__a, __v);
                }
                {
                    let __a = pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, ctrl_attr));
                    let __v = {
                    let __t449: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t449)
                };
                    m.w_i32(__a, __v);
                }
                {
                    pack = ({
                        let __t450: u32 = pCtrl;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t450)
                    } as u32);
                    m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free0)), (pack as i8));
                }
                m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free1)), (pack.wrapping_shr(8u32) as i8));
                m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free2)), (pack.wrapping_shr(16u32) as i8));
                m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free3)), (pack.wrapping_shr(24u32) as i8));
                {
                    let __a = (fp + 0x20);
                    let __v = Ps2F32::from_i32({
                    let __t451: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t451)
                } as i32);
                    m.w_f32(__a, __v);
                }
                {
                    let __a = (fp + 0x20).wrapping_add(4);
                    let __v = Ps2F32::from_i32({
                    let __t452: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t452)
                } as i32);
                    m.w_f32(__a, __v);
                }
                {
                    let __a = (fp + 0x20).wrapping_add(8);
                    let __v = Ps2F32::from_i32({
                    let __t453: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t453)
                } as i32);
                    m.w_f32(__a, __v);
                }
                m.w_f32((fp + 0x20).wrapping_add(0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
                d1 = {
                    let __t454: u32 = pCtrl;
                    (m.call(0x2936a0, &[rt::sx(__t454)], &[]).0 as i32)
                };
                {
                    let __t455: u32 = (fp + 0x40);
                    let __t456: i16 = (d1 as i16);
                    {
                    let _ = m.call(0x133230, &[rt::sx(__t455), __t456 as i64 as u64], &[]);
                }
                };
                {
                    let __t457: u32 = (fp + 0x20);
                    let __t458: u32 = (fp + 0x40);
                    let __t459: u32 = (fp + 0x20);
                    {
                    let _ = m.call(0x103000, &[rt::sx(__t457), rt::sx(__t458), rt::sx(__t459)], &[]);
                }
                };
                let _ = {
                    let __t460: u32 = pCtrl;
                    let __t461: u32 = (fp + 0x30);
                    (m.call(0x2936f0, &[rt::sx(__t460), rt::sx(__t461)], &[]).0 as i32)
                };
                {
                    let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, pos_x));
                    let __v = (m.r_f32((fp + 0x20)) + m.r_f32((fp + 0x30)));
                    m.w_f32(__a, __v);
                }
                _sh124 = m.r_f32((fp + 0x20).wrapping_add(4));
                {
                    let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, pos_y));
                    let __v = (_sh124 + m.r_f32((fp + 0x30).wrapping_add(4)));
                    m.w_f32(__a, __v);
                }
                {
                    let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, pos_z));
                    let __v = (m.r_f32((fp + 0x20).wrapping_add(8)) + m.r_f32((fp + 0x30).wrapping_add(8)));
                    m.w_f32(__a, __v);
                }
                {
                    let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, dir_y));
                    let __v = (d1.wrapping_add((({
                    let __t462: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t462)
                } as i16) as i32)) as i16);
                    m.w_i16(__a, __v);
                }
                pWcore = {
                    let __t463: u32 = pCtrl;
                    let __t464: u32 = pMdlset;
                    (m.call(0x22dd60, &[rt::sx(__t463), rt::sx(__t464)], &[]).0 as u32)
                };
                if (pWcore != 0) {
                    let _ = {
                        let __t465: u32 = pCtrl;
                        let __t466: i32 = d0;
                        let __t467: u32 = pWcore;
                        (m.call(0x22de70, &[rt::sx(__t465), __t466 as i64 as u64, rt::sx(__t467)], &[]).0 as u32)
                    };
                }
            }
            145u32 => {
                d0 = {
                    let __t468: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t468)
                };
                pack = ({
                    let __t469: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t469)
                } as u32);
                d2 = ((pack.wrapping_shr(8u32) & 255u32) as i32);
                d1 = ((pack & 255u32) as i32);
                d3 = ((pack.wrapping_shr(16u32) & 255u32) as i32);
                d4 = ((pack.wrapping_shr(24u32) & 255u32) as i32);
                d5 = {
                    let __t470: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t470)
                };
                let _ = {
                    let __t471: u32 = pCtrl;
                    let __t472: i32 = d0;
                    let __t473: i32 = d1;
                    let __t474: i32 = d2;
                    let __t475: i32 = d3;
                    let __t476: i32 = d4;
                    let __t477: i32 = d5;
                    (m.call(0x28db10, &[rt::sx(__t471), __t472 as i64 as u64, __t473 as i64 as u64, __t474 as i64 as u64, __t475 as i64 as u64, __t476 as i64 as u64, __t477 as i64 as u64], &[]).0 as i32)
                };
            }
            146u32 => {
                d0 = {
                    let __t478: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t478)
                };
                d1 = {
                    let __t479: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t479)
                };
                d2 = {
                    let __t480: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t480)
                };
                d3 = {
                    let __t481: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t481)
                };
                d4 = {
                    let __t482: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t482)
                };
                d5 = {
                    let __t483: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t483)
                };
                {
                    let __a = (fp + 0);
                    let __v = {
                    let __t484: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t484)
                };
                    m.w_i32(__a, __v);
                }
                pWcore = {
                    let __t485: u32 = pCtrl;
                    let __t486: i32 = d0;
                    (m.call(0x22de30, &[rt::sx(__t485), __t486 as i64 as u64], &[]).0 as u32)
                };
                if (pWcore != 0) {
                    's1: {
                        match (m.r_u8(pWcore.wrapping_add(1 /* classWORK_CORE::mKind */)) as i32) {
                            8i32 => {
                                s6 = (m.r_i32((fp + 0)) as i16);
                                m.w_f32(pWcore.wrapping_add(0x698), Ps2F32::from_i32(d1 as i32));
                                m.w_f32(pWcore.wrapping_add(0x69c), Ps2F32::from_i32(d2 as i32));
                                m.w_f32(pWcore.wrapping_add(0x6a0), Ps2F32::from_i32(d3 as i32));
                                m.w_i16(pWcore.wrapping_add(0x6a4), (d4 as i16));
                                m.w_i16(pWcore.wrapping_add(0x6a6), (d5 as i16));
                                m.w_i16(pWcore.wrapping_add(0x6a8), s6);
                            }
                            _ => {}
                        }
                    }
                }
            }
            147u32 => {
                d0 = {
                    let __t487: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t487)
                };
                d1 = {
                    let __t488: u32 = pCtrl;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t488)
                };
                pWcore = {
                    let __t489: u32 = pCtrl;
                    let __t490: i32 = d0;
                    (m.call(0x22de30, &[rt::sx(__t489), __t490 as i64 as u64], &[]).0 as u32)
                };
                if (pWcore != 0) {
                    if (d1 != 0i32) {
                        {
                            let __a = pWcore.wrapping_add(6);
                            let __v = (((m.r_u16(pWcore.wrapping_add(6)) as i32) | 2i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    } else {
                        {
                            let __a = pWcore.wrapping_add(6);
                            let __v = (((m.r_u16(pWcore.wrapping_add(6)) as i32) & (-3i32)) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                }
            }
            148u32 => {
                let _ = {
                    let __t491: u32 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                    (m.call(0x28daa0, &[rt::sx(__t491)], &[]).0 as i32)
                };
                {
                    let __t492: u32 = pCtrl;
                    {
                    let _ = m.call(0x22dba0, &[rt::sx(__t492)], &[]);
                }
                };
                {
                    let __r = 1i32;
                    m.leave(fp);
                    return __r;
                }
            }
            176u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 0i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 0i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            177u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mWait_type));
                    let __v = ({
                    let __t493: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t493)], &[]).0 as i32)
                } as u8);
                    m.w_u8(__a, __v);
                }
            }
            178u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mWait_end_term_id));
                    let __v = ({
                    let __t494: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t494)
                } as u8);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mWait_end_term_arg));
                    let __v = {
                    let __t495: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t495)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            179u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mLockon_dst_id));
                    let __v = ({
                    let __t496: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t496)
                } as u8);
                    m.w_u8(__a, __v);
                }
                d0 = 0i32;
                'l1: loop {
                    m.step();
                    if !((d0 < 3i32)) {
                        break;
                    }
                    {
                        let __a = (pParam.wrapping_add(8 /* EMC_TASK_PARAM::mLockon_dst_arg0 */)).wrapping_add((d0 as u32).wrapping_mul(4));
                        let __v = {
                        let __t497: u32 = pEmc;
                        (m.call(0x22d5c0, &[rt::sx(__t497)], &[]).0 as i32)
                    };
                        m.w_i32(__a, __v);
                    }
                    d0 = d0.wrapping_add(1i32);
                }
            }
            180u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 1i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 0i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            192u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 0i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 1i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            193u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMove_type));
                    let __v = ({
                    let __t498: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t498)], &[]).0 as i32)
                } as u8);
                    m.w_u8(__a, __v);
                }
            }
            194u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMove_dst_id));
                    let __v = ({
                    let __t499: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t499)
                } as u8);
                    m.w_u8(__a, __v);
                }
                d0 = 0i32;
                'l1: loop {
                    m.step();
                    if !((d0 < 3i32)) {
                        break;
                    }
                    {
                        let __a = (pParam.wrapping_add(0x18 /* EMC_TASK_PARAM::mMove_dst_arg0 */)).wrapping_add((d0 as u32).wrapping_mul(4));
                        let __v = {
                        let __t500: u32 = pEmc;
                        (m.call(0x22d5c0, &[rt::sx(__t500)], &[]).0 as i32)
                    };
                        m.w_i32(__a, __v);
                    }
                    d0 = d0.wrapping_add(1i32);
                }
                {
                    let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTask_dst_area_no));
                    let __v = {
                    let __t501: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t501)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            195u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 1i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 1i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            208u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 0i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 2i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            209u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mTurn_type));
                    let __v = ({
                    let __t502: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t502)], &[]).0 as i32)
                } as u8);
                    m.w_u8(__a, __v);
                }
            }
            210u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mTurn_spd_type));
                    let __v = ({
                    let __t503: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t503)], &[]).0 as i32)
                } as i8);
                    m.w_i8(__a, __v);
                }
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mTurn_spd));
                    let __v = ({
                    let __t504: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t504)], &[]).0 as i32)
                } as i16);
                    m.w_i16(__a, __v);
                }
            }
            211u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mTurn_dir_type));
                    let __v = ({
                    let __t505: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t505)], &[]).0 as i32)
                } as u8);
                    m.w_u8(__a, __v);
                }
            }
            212u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mTurn_end_term_id));
                    let __v = ({
                    let __t506: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t506)
                } as u8);
                    m.w_u8(__a, __v);
                }
                d0 = 0i32;
                'l1: loop {
                    m.step();
                    if !((d0 < 3i32)) {
                        break;
                    }
                    {
                        let __a = (pParam.wrapping_add(0x2c /* EMC_TASK_PARAM::mTurn_end_term_arg0 */)).wrapping_add((d0 as u32).wrapping_mul(4));
                        let __v = {
                        let __t507: u32 = pEmc;
                        (m.call(0x22d5c0, &[rt::sx(__t507)], &[]).0 as i32)
                    };
                        m.w_i32(__a, __v);
                    }
                    d0 = d0.wrapping_add(1i32);
                }
            }
            213u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 1i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 2i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            224u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 0i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 3i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
                m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mAttack_hit_flag)), 0i8);
            }
            225u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mAction_id));
                    let __v = ({
                    let __t508: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t508)], &[]).0 as i32)
                } as u8);
                    m.w_u8(__a, __v);
                }
            }
            226u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mAction_type));
                    let __v = ({
                    let __t509: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t509)], &[]).0 as i32)
                } as u8);
                    m.w_u8(__a, __v);
                }
                d0 = 0i32;
                'l1: loop {
                    m.step();
                    if !((d0 < 3i32)) {
                        break;
                    }
                    {
                        let __a = (pParam.wrapping_add(0x3c /* EMC_TASK_PARAM::mAction_type_arg0 */)).wrapping_add((d0 as u32).wrapping_mul(4));
                        let __v = {
                        let __t510: u32 = pEmc;
                        (m.call(0x22d5c0, &[rt::sx(__t510)], &[]).0 as i32)
                    };
                        m.w_i32(__a, __v);
                    }
                    d0 = d0.wrapping_add(1i32);
                }
            }
            227u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mAction_end_term_id));
                    let __v = ({
                    let __t511: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t511)
                } as i8);
                    m.w_i8(__a, __v);
                }
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mAction_end_term_arg));
                    let __v = {
                    let __t512: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t512)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            228u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 1i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 3i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
                m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mAttack_hit_flag)), 0i8);
            }
            240u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 0i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 4i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            241u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMotion_id));
                    let __v = {
                    let __t513: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t513)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            242u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMotion_start_frame));
                    let __v = ({
                    let __t514: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t514)], &[]).0 as i32)
                } as i16);
                    m.w_i16(__a, __v);
                }
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMotion_hokan_frame));
                    let __v = ({
                    let __t515: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t515)], &[]).0 as i32)
                } as i16);
                    m.w_i16(__a, __v);
                }
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMotion_attr));
                    let __v = {
                    let __t516: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t516)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            243u32 => {
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMotion_end_term_id));
                    let __v = {
                    let __t517: u32 = pEmc;
                    em_control_code_cmd_prog_2376d0__emc_read(m, __t517)
                };
                    m.w_i32(__a, __v);
                }
                {
                    let __a = pParam.wrapping_add(off!(EMC_TASK_PARAM, mMotion_end_term_arg));
                    let __v = {
                    let __t518: u32 = pEmc;
                    (m.call(0x22d5c0, &[rt::sx(__t518)], &[]).0 as i32)
                };
                    m.w_i32(__a, __v);
                }
            }
            244u32 => {
                {
                    _sh154 = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                    pEnv = _sh154;
                    d0 = {
                        let __t519: u32 = pEmc;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t519)
                    };
                    d4 = {
                        let __t520: u32 = pEmc;
                        em_control_code_cmd_prog_2376d0__emc_read(m, __t520)
                    };
                    if ((m.r_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCtrl_env_type))) as i32) == 1i32) {
                        if ((d0 as u32) == {
                            let __t521: u32 = m.r_u32(pEnv.wrapping_add(0x21c));
                            let __t522: u32 = 0u32;
                            (m.call(0x23e530, &[rt::sx(__t521), rt::sx(__t522)], &[]).0 as u32)
                        }) {
                            correct_flag = 1i32;
                        }
                    }
                    if !((correct_flag ^ 0i32) != 0) {
                        let _ = {
                            let __t523: u32 = pEmc;
                            let __t524: i32 = d4;
                            (m.call(0x22dca0, &[rt::sx(__t523), __t524 as i64 as u64], &[]).0 as u32)
                        };
                    }
                }
            }
            245u32 => {
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 1i8);
                m.w_i32(pEmc.wrapping_add(off!(classEM_CTRLCODE, mTask_id)), 4i32);
                m.w_i32(pEmc.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0i32);
                m.w_i8(pEmc.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 1i8);
            }
            _ => {}
        }
    }
    {
        let __r = end_status;
        m.leave(fp);
        return __r;
    }
}

fn em_control_code_cmd_prog_2376d0__work_pos_get(m: &mut Mem<'_>, mut pWork: u32, mut pos: u32, mut pArea: u32) {
    's0: {
        match (m.r_u8(pWork.wrapping_add(1 /* classWORK_CORE::mKind */)) as i32) {
            0i32 | 1i32 | 2i32 | 4i32 | 8i32 => {
                {
                    let __t1: u32 = pos;
                    let __t2: u32 = pWork.wrapping_add(0x90 /* classWORK_CORE::mPos */);
                    em_control_code_cmd_prog_2376d0__scevu0copyvector(m, __t1, __t2)
                };
                if ((pArea as u32) != 0u32) {
                    {
                        let __a = pArea;
                        let __v = (m.r_u16(0x4be2e8u32) as i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            64i32 | 65i32 | 66i32 | 68i32 | 72i32 => {
                {
                    let __t3: u32 = pos;
                    let __t4: u32 = pWork.wrapping_add(0x50 /* classWORK_CORE::mFloor_pos */);
                    em_control_code_cmd_prog_2376d0__vu0copyvectorsched(m, __t3, __t4)
                };
                if ((pArea as u32) != 0u32) {
                    {
                        let __a = pArea;
                        let __v = m.r_i32(pWork.wrapping_add(0x44 /* classWORK_CORE::mArea */));
                        m.w_i32(__a, __v);
                    }
                }
            }
            _ => {}
        }
    }
}

/// `sceVu0CopyVector`: retail inline assembly, ported in `vu0lib`.
fn em_control_code_cmd_prog_2376d0__scevu0copyvector(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

/// `Vu0CopyVectorSched`: retail inline assembly, ported in `vu0lib`.
fn em_control_code_cmd_prog_2376d0__vu0copyvectorsched(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

fn em_control_code_cmd_prog_2376d0__target_lock_set(m: &mut Mem<'_>, mut pCtrl: u32, mut flag: i32) {
    {
        let __t1 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag));
        {
            let __a = __t1;
            let __v = (((m.r_u16(__t1) as i32) | flag) as u16);
            m.w_u16(__a, __v);
        }
    }
    if ((flag & 1i32) != 0) {
        if (((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag))) as i32) & 1i32) != 0) {
            {
                let __a = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lost_check_timer));
                let __v = m.r_i16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lost_time)));
                m.w_i16(__a, __v);
            }
            m.w_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCharacter_target_sight_flag)), 1i8);
        }
    }
}

/// `Vu0IntToFloat`: retail inline assembly, ported in `vu0lib`.
fn em_control_code_cmd_prog_2376d0__vu0inttofloat(m: &mut Mem<'_>, p0: i32) -> Ps2F32 {
    crate::vu0lib::vu0_int_to_float(m, p0)
}

fn em_control_code_cmd_prog_2376d0__emc_read(m: &mut Mem<'_>, mut p: u32) -> i32 {
    return { let __a = {
        let __t1 = ((m.r_u32(p.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add((({ let __a = (m.r_u32(p.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as i32).wrapping_mul(4i32) as u32));
        let __t2: u32 = m.r_u32(__t1);
        {
            let __a = __t1;
            let __v = (m.r_u32(__t1)).wrapping_add(4);
            m.w_u32(__a, __v);
        }
        __t2
    }; m.r_i32(__a) };
}

pub(super) fn run_2376d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(em_control_code_cmd_prog_2376d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as u32) as u32), Ps2F32::ZERO)
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mAction_end_term_arg) == 0x4c);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mAction_end_term_id) == 0x48);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mAction_id) == 0x38);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mAction_type) == 0x39);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mLockon_dst_id) == 0x2);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMotion_attr) == 0x54);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMotion_end_term_arg) == 0x60);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMotion_end_term_id) == 0x5c);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMotion_hokan_frame) == 0x5a);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMotion_id) == 0x50);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMotion_start_frame) == 0x58);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMove_dst_id) == 0x15);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mMove_type) == 0x14);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mTurn_dir_type) == 0x28);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mTurn_end_term_id) == 0x29);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mTurn_spd) == 0x26);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mTurn_spd_type) == 0x25);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mTurn_type) == 0x24);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mWait_end_term_arg) == 0x4);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mWait_end_term_id) == 0x1);
    assert!(core::mem::offset_of!(sor_types::EMC_TASK_PARAM, mWait_type) == 0x0);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, pRead_adr) == 0x28);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, read_depth) == 0x5);
    assert!(core::mem::offset_of!(sor_types::EMC_WORK_INIT_TBL, core) == 0x0);
    assert!(core::mem::offset_of!(sor_types::EMC_WORK_INIT_TBL, ctrl_attr) == 0x20);
    assert!(core::mem::offset_of!(sor_types::EMC_WORK_INIT_TBL, ctrl_type) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::EMPLOT_INDICATE_AREA_WORK, pChar) == 0xc);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, be_flag) == 0x0);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, dir_y) == 0x18);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, free0) == 0x8);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, free1) == 0x9);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, free2) == 0xa);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, free3) == 0xb);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, group) == 0x1);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, id) == 0x2);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, kind) == 0x4);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, pos_x) == 0xc);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, pos_y) == 0x10);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, pos_z) == 0x14);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, type_) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mAtck_type_reg) == 0x70e);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mAttack_hit_flag) == 0xbae);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mCharacter_target_sight_flag) == 0x659);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mCtrl_env_type) == 0x63c);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mDamage_pos_target) == 0x6c0);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mEm_sys_call_no) == 0xba0);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mFar_dist_range) == 0x660);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mHearing_rad) == 0x650);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mLost_mask_group_bit) == 0x658);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mMeasure_sys_flag) == 0x674);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mNear_dist_range) == 0x65c);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mSight_ang_y) == 0x656);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mSight_char_num) == 0x810);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mSight_char_search_flag) == 0x811);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mSight_rad) == 0x64c);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mSound_target) == 0x6d0);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_detect_flag) == 0x706);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_lock_flag) == 0x708);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_lost_check_timer) == 0x682);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_lost_flag) == 0x70a);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_lost_time) == 0x680);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_set_flag) == 0x704);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTask_dst_area_no) == 0xb74);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTask_param) == 0x834);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpCall_target) == 0x6e0);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpCarry_target) == 0x6a8);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpCharacter_target) == 0x69c);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpCtrl_env_class) == 0x640);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpDamage_target) == 0x6ac);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpOm_target) == 0x6e4);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpSharing_class) == 0x648);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpSight_target) == 0x6a0);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpTouch_target) == 0x6b0);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpWeapon_target) == 0x6a4);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_result_reg) == 0x5d4);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_task_resume_break_flag) == 0x635);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_task_wait_flag) == 0x634);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mTask_id) == 0x62c);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpCurrent_thread) == 0x5c4);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpReleation_adr) == 0x0);
};

