//! `c_em_ctrlcode` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classEM_CTRLCODE::emc_read_core` at `0x22e890` (11244 bytes), from `c_em_ctrlcode/22e890_emc_read_core.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - calls through a pointer: argument registers the declared type does not use are passed through from this function's own arguments, as the original leaves them
pub fn emc_read_core_22e890(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    emc_read_core_22e890_body(&mut m, this)
}

fn emc_read_core_22e890_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let fp = m.enter(0x44);
    let mut stop_flag: i32 = 0i32;
    let mut end_status: i32 = 0i32;
    let mut result: i32 = 0i32;
    let mut not_flag: u32 = 0u32;
    let mut correct_flag: u32 = 0u32;
    let mut code0: u32 = 0u32;
    let mut d0: i32 = 0i32;
    let mut d1: i32 = 0i32;
    let mut d2: i32 = 0i32;
    let mut d3: i32 = 0i32;
    let mut d4: i32 = 0i32;
    let mut d5: i32 = 0i32;
    let mut type0: i32 = 0i32;
    let mut type1: i32 = 0i32;
    let mut secure_cnt: i32 = 0i32;
    let mut cmd: u32 = 0u32;
    let mut prog_id: i32 = 0i32;
    let mut pCmd_adr: u32 = 0u32;
    let mut pCode_adr: u32 = 0u32;
    let mut pack: u32 = 0u32;
    let mut pObj: u32 = 0u32;
    let mut pMdlset: u32 = 0u32;
    let mut resume_set_cancel: i32 = 0i32;
    let mut pTh: u32 = 0u32;
    let mut pTable_head: u32 = 0u32;
    let mut lv: i64 = 0i64;
    let mut pInfo: u32 = 0u32;
    let mut pW: u32 = 0u32;
    let mut pW_2: u32 = 0u32;
    let mut pW_3: u32 = 0u32;
    let mut pInfo_2: u32 = 0u32;
    let mut pNext: u32 = 0u32;
    let mut pW_4: u32 = 0u32;
    pMdlset = 0x520180u32;
    end_status = 0i32;
    stop_flag = 0i32;
    secure_cnt = 0x1000i32;
    'l0: while (stop_flag == 0i32) {
        m.step();
        secure_cnt = secure_cnt.wrapping_sub(1i32);
        if (secure_cnt == 0i32) {
            end_status = (-1i32);
            break 'l0;
        }
        pCmd_adr = { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) };
        if !(pCmd_adr != 0) {
            end_status = (-1i32);
            break 'l0;
        }
        if (((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_suspend_delay_adr))) != 0) && (m.r_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_suspend_delay_depth))) == ({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as i32))) && ((pCmd_adr as u32) >= (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_suspend_delay_adr))) as u32))) {
            m.w_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_suspend_delay_adr)), 0x0u32);
            stop_flag = 1i32;
            end_status = stop_flag;
            break 'l0;
        }
        resume_set_cancel = 0i32;
        cmd = { let __a = {
            let __t1 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
            let __t2: u32 = m.r_u32(__t1);
            {
                let __a = __t1;
                let __v = (m.r_u32(__t1)).wrapping_add(4);
                m.w_u32(__a, __v);
            }
            __t2
        }; m.r_u32(__a) };
        's1: {
            match cmd {
                0u32 => {
                    stop_flag = 1i32;
                    end_status = 0i32;
                }
                1u32 => {
                    {
                        code0 = { let __a = {
                            let __t3 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t4: u32 = m.r_u32(__t3);
                            {
                                let __a = __t3;
                                let __v = (m.r_u32(__t3)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t4
                        }; m.r_u32(__a) };
                        d0 = ({ let __a = {
                            let __t5 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t6: u32 = m.r_u32(__t5);
                            {
                                let __a = __t5;
                                let __v = (m.r_u32(__t5)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t6
                        }; m.r_u32(__a) } as i32);
                        if (code0 == { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(0x70 /* EMC_THREAD_WORK::thread_id */)).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) }) {
                            correct_flag = 1u32;
                        } else {
                            correct_flag = 0u32;
                        }
                        if !(correct_flag != 0) {
                            let _ = {
                                let __t7: u32 = this;
                                let __t8: i32 = d0;
                                (m.call(0x22dca0, &[rt::sx(__t7), __t8 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                2u32 => {
                    if (({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, id)); m.r_i8(__a) } as i32) == 0i32) {
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mWatch_func_result_reg));
                            let __v = ({
                            let __t9: u32 = this;
                            (m.call(0x22d5c0, &[rt::sx(__t9)], &[]).0 as i32)
                        } as i16);
                            m.w_i16(__a, __v);
                        }
                    } else {
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mFunc_result_reg));
                            let __v = ({
                            let __t10: u32 = this;
                            (m.call(0x22d5c0, &[rt::sx(__t10)], &[]).0 as i32)
                        } as i16);
                            m.w_i16(__a, __v);
                        }
                    }
                    stop_flag = 1i32;
                    end_status = 0i32;
                }
                4u32 => {
                    {
                        code0 = { let __a = {
                            let __t11 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t12: u32 = m.r_u32(__t11);
                            {
                                let __a = __t11;
                                let __v = (m.r_u32(__t11)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t12
                        }; m.r_u32(__a) };
                        d0 = ({ let __a = {
                            let __t13 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t14: u32 = m.r_u32(__t13);
                            {
                                let __a = __t13;
                                let __v = (m.r_u32(__t13)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t14
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t15 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t16: u32 = m.r_u32(__t15);
                            {
                                let __a = __t15;
                                let __v = (m.r_u32(__t15)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t16
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t17 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t18: u32 = m.r_u32(__t17);
                            {
                                let __a = __t17;
                                let __v = (m.r_u32(__t17)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t18
                        }; m.r_u32(__a) } as i32);
                        if ((d0 as u32) == { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(0x70 /* EMC_THREAD_WORK::thread_id */)).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) }) {
                            correct_flag = 1u32;
                        } else {
                            correct_flag = 0u32;
                        }
                        if !(correct_flag != 0) {
                            let _ = {
                                let __t19: u32 = this;
                                let __t20: i32 = d1;
                                (m.call(0x22dca0, &[rt::sx(__t19), __t20 as i64 as u64], &[]).0 as u32)
                            };
                            break 's1;
                        }
                        {
                            let __t21 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            {
                                let __a = __t21;
                                let __v = (m.r_u32(__t21)).wrapping_add(({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, data_no))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_mul(code0.wrapping_add(1u32)));
                                m.w_u32(__a, __v);
                            }
                        }
                        's2: {
                            match code0 {
                                0u32 => {
                                    {
                                        let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                        let __v = ({ let __a = {
                                        let __t22 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                                        let __t23: u32 = m.r_u32(__t22);
                                        {
                                            let __a = __t22;
                                            let __v = (m.r_u32(__t22)).wrapping_add(1);
                                            m.w_u32(__a, __v);
                                        }
                                        __t23
                                    }; m.r_u8(__a) } as i32);
                                        m.w_i32(__a, __v);
                                    }
                                }
                                1u32 => {
                                    {
                                        let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                        let __v = ({ let __a = {
                                        let __t24 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                                        let __t25: u32 = m.r_u32(__t24);
                                        {
                                            let __a = __t24;
                                            let __v = (m.r_u32(__t24)).wrapping_add(1);
                                            m.w_u32(__a, __v);
                                        }
                                        __t25
                                    }; m.r_u8(__a) } as i32);
                                        m.w_i32(__a, __v);
                                    }
                                    {
                                        let __t26 = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                        {
                                            let __a = __t26;
                                            let __v = (m.r_i32(__t26) | ({ let __a = {
                                            let __t27 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                                            let __t28: u32 = m.r_u32(__t27);
                                            {
                                                let __a = __t27;
                                                let __v = (m.r_u32(__t27)).wrapping_add(1);
                                                m.w_u32(__a, __v);
                                            }
                                            __t28
                                        }; m.r_u8(__a) } as i32).wrapping_shl(8u32));
                                            m.w_i32(__a, __v);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                        stop_flag = 1i32;
                        end_status = 0i32;
                        break 's1;
                    }
                }
                5u32 => {
                    {
                        code0 = { let __a = {
                            let __t29 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t30: u32 = m.r_u32(__t29);
                            {
                                let __a = __t29;
                                let __v = (m.r_u32(__t29)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t30
                        }; m.r_u32(__a) };
                        not_flag = (code0 & 255u32);
                        d0 = ((code0.wrapping_shr(8u32) & 255u32) as i32);
                        d1 = ((code0.wrapping_shr(16u32) & 255u32) as i32);
                        d2 = ((code0.wrapping_shr(24u32) & 255u32) as i32);
                        d3 = ({ let __a = {
                            let __t31 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t32: u32 = m.r_u32(__t31);
                            {
                                let __a = __t31;
                                let __v = (m.r_u32(__t31)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t32
                        }; m.r_u32(__a) } as i32);
                        result = {
                            let __t33: u32 = this;
                            let __t34: i32 = d0;
                            let __t35: i32 = d1;
                            let __t36: i32 = d2;
                            (m.call(0x22dfd0, &[rt::sx(__t33), __t34 as i64 as u64, __t35 as i64 as u64, __t36 as i64 as u64], &[]).0 as i32)
                        };
                        if !((not_flag ^ (result as u32)) != 0) {
                            let _ = {
                                let __t37: u32 = this;
                                let __t38: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t37), __t38 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                6u32 => {
                    {
                        code0 = { let __a = {
                            let __t39 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t40: u32 = m.r_u32(__t39);
                            {
                                let __a = __t39;
                                let __v = (m.r_u32(__t39)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t40
                        }; m.r_u32(__a) };
                        not_flag = (code0 & 0xffffu32);
                        d0 = ((code0.wrapping_shr(16u32) & 0xffffu32) as i32);
                        d1 = ({ let __a = {
                            let __t41 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t42: u32 = m.r_u32(__t41);
                            {
                                let __a = __t41;
                                let __v = (m.r_u32(__t41)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t42
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t43 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t44: u32 = m.r_u32(__t43);
                            {
                                let __a = __t43;
                                let __v = (m.r_u32(__t43)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t44
                        }; m.r_u32(__a) } as i32);
                        d3 = ({ let __a = {
                            let __t45 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t46: u32 = m.r_u32(__t45);
                            {
                                let __a = __t45;
                                let __v = (m.r_u32(__t45)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t46
                        }; m.r_u32(__a) } as i32);
                        {
                            's2: {
                                match {
                                    let __t47: u32 = this;
                                    let __t48: u32 = (fp + 0x18);
                                    let __t49: u32 = (fp + 0x20);
                                    let __t50: i32 = d0;
                                    (m.call(0x22e710, &[rt::sx(__t47), rt::sx(__t48), rt::sx(__t49), __t50 as i64 as u64], &[]).0 as i32)
                                } {
                                    1i32 => {
                                        result = {
                                            let __t51: u32 = this;
                                            let __t52: i64 = m.r_i64((fp + 0x18));
                                            let __t53: i64 = (d1 as i64);
                                            let __t54: i32 = d2;
                                            (m.call(0x22e140, &[rt::sx(__t51), __t52 as u64, __t53 as u64, __t54 as i64 as u64], &[]).0 as i32)
                                        };
                                    }
                                    2i32 => {
                                        result = {
                                            let __t55: u32 = this;
                                            let __t56: Ps2F32 = m.r_f32((fp + 0x20));
                                            let __t57: Ps2F32 = {
                                            let __l = ((d1 as i64)) as i64;
                                            m.call(0x12b410, &[__l as u64], &[]).1
                                        };
                                            let __t58: i32 = d2;
                                            (m.call(0x22e2a0, &[rt::sx(__t55), __t58 as i64 as u64], &[__t56, __t57]).0 as i32)
                                        };
                                    }
                                    _ => {
                                        result = 0i32;
                                    }
                                }
                            }
                        }
                        if !((not_flag ^ (result as u32)) != 0) {
                            let _ = {
                                let __t59: u32 = this;
                                let __t60: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t59), __t60 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                7u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t61 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t62: u32 = m.r_u32(__t61);
                            {
                                let __a = __t61;
                                let __v = (m.r_u32(__t61)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t62
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t63 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t64: u32 = m.r_u32(__t63);
                            {
                                let __a = __t63;
                                let __v = (m.r_u32(__t63)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t64
                        }; m.r_u32(__a) } as i32);
                        if (d0 < 0i32) {
                            pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        } else {
                            pTh = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((d0 as u32).wrapping_mul(0xb4));
                        }
                        if !(m.r_i8(pTh.wrapping_add(off!(EMC_THREAD_WORK, resume_flag))) != 0) {
                            let _ = {
                                let __t65: u32 = this;
                                let __t66: i32 = d1;
                                (m.call(0x22dca0, &[rt::sx(__t65), __t66 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                8u32 => {
                    d3 = ({ let __a = {
                        let __t67 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                        let __t68: u32 = m.r_u32(__t67);
                        {
                            let __a = __t67;
                            let __v = (m.r_u32(__t67)).wrapping_add(4);
                            m.w_u32(__a, __v);
                        }
                        __t68
                    }; m.r_u32(__a) } as i32);
                    let _ = {
                        let __t69: u32 = this;
                        let __t70: i32 = d3;
                        (m.call(0x22dca0, &[rt::sx(__t69), __t70 as i64 as u64], &[]).0 as u32)
                    };
                }
                9u32 => {
                    stop_flag = 1i32;
                    end_status = 0i32;
                    {
                        let __t71: u32 = this;
                        {
                        let _ = m.call(0x22dc50, &[rt::sx(__t71)], &[]);
                    }
                    };
                }
                10u32 => {
                    {
                        code0 = { let __a = {
                            let __t72 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t73: u32 = m.r_u32(__t72);
                            {
                                let __a = __t72;
                                let __v = (m.r_u32(__t72)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t73
                        }; m.r_u32(__a) };
                        not_flag = (code0 & 0xffffu32);
                        d0 = ((code0.wrapping_shr(16u32) & 0xffffu32) as i32);
                        d1 = ({ let __a = {
                            let __t74 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t75: u32 = m.r_u32(__t74);
                            {
                                let __a = __t74;
                                let __v = (m.r_u32(__t74)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t75
                        }; m.r_u32(__a) } as i32);
                        d4 = ({ let __a = {
                            let __t76 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t77: u32 = m.r_u32(__t76);
                            {
                                let __a = __t76;
                                let __v = (m.r_u32(__t76)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t77
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t78 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t79: u32 = m.r_u32(__t78);
                            {
                                let __a = __t78;
                                let __v = (m.r_u32(__t78)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t79
                        }; m.r_u32(__a) } as i32);
                        d3 = ({ let __a = {
                            let __t80 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t81: u32 = m.r_u32(__t80);
                            {
                                let __a = __t80;
                                let __v = (m.r_u32(__t80)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t81
                        }; m.r_u32(__a) } as i32);
                        m.w_i64((fp + 0), ((d1 as i64).wrapping_shl(32u32) | ((d4 as i64) & 0xffffffffi64)));
                        lv = m.r_i64((fp + 0));
                        {
                            's2: {
                                match {
                                    let __t82: u32 = this;
                                    let __t83: u32 = (fp + 0x28);
                                    let __t84: u32 = (fp + 0x30);
                                    let __t85: i32 = d0;
                                    (m.call(0x22e710, &[rt::sx(__t82), rt::sx(__t83), rt::sx(__t84), __t85 as i64 as u64], &[]).0 as i32)
                                } {
                                    1i32 => {
                                        result = {
                                            let __t86: u32 = this;
                                            let __t87: i64 = m.r_i64((fp + 0x28));
                                            let __t88: i64 = lv;
                                            let __t89: i32 = d2;
                                            (m.call(0x22e140, &[rt::sx(__t86), __t87 as u64, __t88 as u64, __t89 as i64 as u64], &[]).0 as i32)
                                        };
                                    }
                                    2i32 => {
                                        result = {
                                            let __t90: u32 = this;
                                            let __t91: Ps2F32 = m.r_f32((fp + 0x30));
                                            let __t92: Ps2F32 = {
                                            let __l = (lv) as i64;
                                            m.call(0x12b410, &[__l as u64], &[]).1
                                        };
                                            let __t93: i32 = d2;
                                            (m.call(0x22e2a0, &[rt::sx(__t90), __t93 as i64 as u64], &[__t91, __t92]).0 as i32)
                                        };
                                    }
                                    _ => {
                                        result = 0i32;
                                    }
                                }
                            }
                        }
                        if !((not_flag ^ (result as u32)) != 0) {
                            let _ = {
                                let __t94: u32 = this;
                                let __t95: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t94), __t95 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                11u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t96 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t97: u32 = m.r_u32(__t96);
                            {
                                let __a = __t96;
                                let __v = (m.r_u32(__t96)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t97
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t98 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t99: u32 = m.r_u32(__t98);
                            {
                                let __a = __t98;
                                let __v = (m.r_u32(__t98)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t99
                        }; m.r_u32(__a) } as i32);
                        if ({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(0x70 /* EMC_THREAD_WORK::thread_id */)).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) } != (d0 as u32)) {
                            let _ = {
                                let __t100: u32 = this;
                                let __t101: i32 = d1;
                                (m.call(0x22dca0, &[rt::sx(__t100), __t101 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                12u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t102 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t103: u32 = m.r_u32(__t102);
                            {
                                let __a = __t102;
                                let __v = (m.r_u32(__t102)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t103
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t104 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t105: u32 = m.r_u32(__t104);
                            {
                                let __a = __t104;
                                let __v = (m.r_u32(__t104)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t105
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t106 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t107: u32 = m.r_u32(__t106);
                            {
                                let __a = __t106;
                                let __v = (m.r_u32(__t106)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t107
                        }; m.r_u32(__a) } as i32);
                        if (d0 < 0i32) {
                            pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        } else {
                            pTh = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((d0 as u32).wrapping_mul(0xb4));
                        }
                        if ((m.r_u8(pTh.wrapping_add(0xb0 /* EMC_THREAD_WORK::flow_no */)) as i32) != d1) {
                            let _ = {
                                let __t108: u32 = this;
                                let __t109: i32 = d2;
                                (m.call(0x22dca0, &[rt::sx(__t108), __t109 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                13u32 => {
                    {
                        code0 = { let __a = {
                            let __t110 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t111: u32 = m.r_u32(__t110);
                            {
                                let __a = __t110;
                                let __v = (m.r_u32(__t110)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t111
                        }; m.r_u32(__a) };
                        d2 = ((code0.wrapping_shr(8u32) & 255u32) as i32);
                        d3 = ((code0.wrapping_shr(16u32) & 255u32) as i32);
                        d1 = ({ let __a = {
                            let __t112 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t113: u32 = m.r_u32(__t112);
                            {
                                let __a = __t112;
                                let __v = (m.r_u32(__t112)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t113
                        }; m.r_u32(__a) } as i32);
                        if (({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(0xb1 /* EMC_THREAD_WORK::flow_step_rno0 */)).wrapping_add((d2 as u32)); m.r_u8(__a) } as i32) != d3) {
                            let _ = {
                                let __t114: u32 = this;
                                let __t115: i32 = d1;
                                (m.call(0x22dca0, &[rt::sx(__t114), __t115 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                14u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t116 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t117: u32 = m.r_u32(__t116);
                            {
                                let __a = __t116;
                                let __v = (m.r_u32(__t116)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t117
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t118 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t119: u32 = m.r_u32(__t118);
                            {
                                let __a = __t118;
                                let __v = (m.r_u32(__t118)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t119
                        }; m.r_u32(__a) } as i32);
                        if ((m.r_i16(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_run_thread))) as i32) != d0) {
                            let _ = {
                                let __t120: u32 = this;
                                let __t121: i32 = d1;
                                (m.call(0x22dca0, &[rt::sx(__t120), __t121 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                15u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t122 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t123: u32 = m.r_u32(__t122);
                            {
                                let __a = __t122;
                                let __v = (m.r_u32(__t122)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t123
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t124 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t125: u32 = m.r_u32(__t124);
                            {
                                let __a = __t124;
                                let __v = (m.r_u32(__t124)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t125
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t126 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t127: u32 = m.r_u32(__t126);
                            {
                                let __a = __t126;
                                let __v = (m.r_u32(__t126)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t127
                        }; m.r_u32(__a) } as i32);
                        d3 = ({ let __a = {
                            let __t128 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t129: u32 = m.r_u32(__t128);
                            {
                                let __a = __t128;
                                let __v = (m.r_u32(__t128)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t129
                        }; m.r_u32(__a) } as i32);
                        d4 = ({ let __a = {
                            let __t130 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t131: u32 = m.r_u32(__t130);
                            {
                                let __a = __t130;
                                let __v = (m.r_u32(__t130)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t131
                        }; m.r_u32(__a) } as i32);
                        d5 = ({ let __a = {
                            let __t132 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t133: u32 = m.r_u32(__t132);
                            {
                                let __a = __t132;
                                let __v = (m.r_u32(__t132)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t133
                        }; m.r_u32(__a) } as i32);
                        result = 0i32;
                        if (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpPreset_func_prog_adr))) != 0) {
                            result = {
                                let __t140: u32 = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpPreset_func_prog_adr)));
                                let __t134: u32 = this;
                                let __t135: i32 = d0;
                                let __t136: i32 = d1;
                                let __t137: i32 = d2;
                                let __t138: i32 = d3;
                                let __t139: i32 = d4;
                                (m.call_through(__t140, &[rt::sx(__t134), __t135 as i64 as u64, __t136 as i64 as u64, __t137 as i64 as u64, __t138 as i64 as u64, __t139 as i64 as u64], &[]).0 as i32)
                            };
                        }
                        if !(result != 0) {
                            let _ = {
                                let __t141: u32 = this;
                                let __t142: i32 = d5;
                                (m.call(0x22dca0, &[rt::sx(__t141), __t142 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                32u32 => {
                    {
                        prog_id = ({ let __a = {
                            let __t143 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t144: u32 = m.r_u32(__t143);
                            {
                                let __a = __t143;
                                let __v = (m.r_u32(__t143)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t144
                        }; m.r_u32(__a) } as i32);
                        d0 = ({ let __a = {
                            let __t145 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t146: u32 = m.r_u32(__t145);
                            {
                                let __a = __t145;
                                let __v = (m.r_u32(__t145)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t146
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t147 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t148: u32 = m.r_u32(__t147);
                            {
                                let __a = __t147;
                                let __v = (m.r_u32(__t147)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t148
                        }; m.r_u32(__a) } as i32);
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                            let __v = {
                            let __t149: u32 = this;
                            let __t150: u32 = (prog_id as u32);
                            let __t151: u32 = (d0 as u32);
                            let __t152: i32 = d1;
                            (m.call(0x22d690, &[rt::sx(__t149), rt::sx(__t150), rt::sx(__t151), __t152 as i64 as u64], &[]).0 as i32)
                        };
                            m.w_i32(__a, __v);
                        }
                        break 's1;
                    }
                }
                33u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t153 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t154: u32 = m.r_u32(__t153);
                            {
                                let __a = __t153;
                                let __v = (m.r_u32(__t153)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t154
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t155 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t156: u32 = m.r_u32(__t155);
                            {
                                let __a = __t155;
                                let __v = (m.r_u32(__t155)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t156
                        }; m.r_u32(__a) } as i32);
                        prog_id = ({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_program_id))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) } as i32);
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                            let __v = {
                            let __t157: u32 = this;
                            let __t158: u32 = (prog_id as u32);
                            let __t159: u32 = (d0 as u32);
                            let __t160: i32 = d1;
                            (m.call(0x22d690, &[rt::sx(__t157), rt::sx(__t158), rt::sx(__t159), __t160 as i64 as u64], &[]).0 as i32)
                        };
                            m.w_i32(__a, __v);
                        }
                        break 's1;
                    }
                }
                34u32 => {
                    {
                        code0 = { let __a = {
                            let __t161 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t162: u32 = m.r_u32(__t161);
                            {
                                let __a = __t161;
                                let __v = (m.r_u32(__t161)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t162
                        }; m.r_u32(__a) };
                        d0 = ((code0 & 255u32) as i32);
                        d1 = ((code0.wrapping_shr(8u32) & 255u32) as i32);
                        d2 = ((code0.wrapping_shr(16u32) & 255u32) as i32);
                        d3 = ((code0.wrapping_shr(24u32) & 255u32) as i32);
                        type0 = {
                            let __t163: u32 = this;
                            let __t164: u32 = (fp + 0);
                            let __t165: u32 = (fp + 0x10);
                            let __t166: i32 = d1;
                            (m.call(0x22e710, &[rt::sx(__t163), rt::sx(__t164), rt::sx(__t165), __t166 as i64 as u64], &[]).0 as i32)
                        };
                        type1 = {
                            let __t167: u32 = this;
                            let __t168: u32 = (fp + 8);
                            let __t169: u32 = (fp + 0x14);
                            let __t170: i32 = d2;
                            (m.call(0x22e710, &[rt::sx(__t167), rt::sx(__t168), rt::sx(__t169), __t170 as i64 as u64], &[]).0 as i32)
                        };
                        's2: {
                            match type0 {
                                1i32 => {
                                    's3: {
                                        match type1 {
                                            1i32 => {
                                                {
                                                    let __a = (fp + 0);
                                                    let __v = ({
                                                    let __t171: u32 = this;
                                                    let __t172: i64 = m.r_i64((fp + 0));
                                                    let __t173: i64 = m.r_i64((fp + 8));
                                                    let __t174: i32 = d3;
                                                    (m.call(0x22e4b0, &[rt::sx(__t171), __t172 as u64, __t173 as u64, __t174 as i64 as u64], &[]).0 as i32)
                                                } as i64);
                                                    m.w_i64(__a, __v);
                                                }
                                            }
                                            2i32 => {
                                                {
                                                    let __a = (fp + 0);
                                                    let __v = ({
                                                    let __t175: u32 = this;
                                                    let __t176: i64 = m.r_i64((fp + 0));
                                                    let __t177: i64 = ((m.r_f32((fp + 0x14)).to_i32() as i32) as i64);
                                                    let __t178: i32 = d3;
                                                    (m.call(0x22e4b0, &[rt::sx(__t175), __t176 as u64, __t177 as u64, __t178 as i64 as u64], &[]).0 as i32)
                                                } as i64);
                                                    m.w_i64(__a, __v);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    {
                                        let __t179: u32 = this;
                                        let __t180: i32 = (m.r_i64((fp + 0)) as i32);
                                        let __t181: Ps2F32 = {
                                        let __l = (m.r_i64((fp + 0))) as i64;
                                        m.call(0x12b410, &[__l as u64], &[]).1
                                    };
                                        let __t182: i32 = d0;
                                        {
                                        let _ = m.call(0x22e610, &[rt::sx(__t179), __t180 as i64 as u64, __t182 as i64 as u64], &[__t181]);
                                    }
                                    };
                                }
                                2i32 => {
                                    's3: {
                                        match type1 {
                                            1i32 => {
                                                {
                                                    let __a = (fp + 0x10);
                                                    let __v = {
                                                    let __t183: u32 = this;
                                                    let __t184: Ps2F32 = m.r_f32((fp + 0x10));
                                                    let __t185: Ps2F32 = {
                                                    let __l = (m.r_i64((fp + 8))) as i64;
                                                    m.call(0x12b410, &[__l as u64], &[]).1
                                                };
                                                    let __t186: i32 = d3;
                                                    m.call(0x22e3c0, &[rt::sx(__t183), __t186 as i64 as u64], &[__t184, __t185]).1
                                                };
                                                    m.w_f32(__a, __v);
                                                }
                                            }
                                            2i32 => {
                                                {
                                                    let __a = (fp + 0x10);
                                                    let __v = {
                                                    let __t187: u32 = this;
                                                    let __t188: Ps2F32 = m.r_f32((fp + 0x10));
                                                    let __t189: Ps2F32 = m.r_f32((fp + 0x14));
                                                    let __t190: i32 = d3;
                                                    m.call(0x22e3c0, &[rt::sx(__t187), __t190 as i64 as u64], &[__t188, __t189]).1
                                                };
                                                    m.w_f32(__a, __v);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    {
                                        let __t191: u32 = this;
                                        let __t192: i32 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                        let __t193: Ps2F32 = m.r_f32((fp + 0x10));
                                        let __t194: i32 = d0;
                                        {
                                        let _ = m.call(0x22e610, &[rt::sx(__t191), __t192 as i64 as u64, __t194 as i64 as u64], &[__t193]);
                                    }
                                    };
                                }
                                _ => {}
                            }
                        }
                        break 's1;
                    }
                }
                35u32 => {
                    {
                        code0 = { let __a = {
                            let __t195 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t196: u32 = m.r_u32(__t195);
                            {
                                let __a = __t195;
                                let __v = (m.r_u32(__t195)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t196
                        }; m.r_u32(__a) };
                        d0 = ((code0 & 255u32) as i32);
                        d1 = ((code0.wrapping_shr(8u32) & 255u32) as i32);
                        d3 = ((code0.wrapping_shr(16u32) & 255u32) as i32);
                        d2 = ({ let __a = {
                            let __t197 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t198: u32 = m.r_u32(__t197);
                            {
                                let __a = __t197;
                                let __v = (m.r_u32(__t197)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t198
                        }; m.r_u32(__a) } as i32);
                        type0 = {
                            let __t199: u32 = this;
                            let __t200: u32 = (fp + 0);
                            let __t201: u32 = (fp + 0x10);
                            let __t202: i32 = d1;
                            (m.call(0x22e710, &[rt::sx(__t199), rt::sx(__t200), rt::sx(__t201), __t202 as i64 as u64], &[]).0 as i32)
                        };
                        's2: {
                            match type0 {
                                1i32 => {
                                    {
                                        let __a = (fp + 0);
                                        let __v = ({
                                        let __t203: u32 = this;
                                        let __t204: i64 = m.r_i64((fp + 0));
                                        let __t205: i64 = (d2 as i64);
                                        let __t206: i32 = d3;
                                        (m.call(0x22e4b0, &[rt::sx(__t203), __t204 as u64, __t205 as u64, __t206 as i64 as u64], &[]).0 as i32)
                                    } as i64);
                                        m.w_i64(__a, __v);
                                    }
                                    {
                                        let __t207: u32 = this;
                                        let __t208: i32 = (m.r_i64((fp + 0)) as i32);
                                        let __t209: Ps2F32 = {
                                        let __l = (m.r_i64((fp + 0))) as i64;
                                        m.call(0x12b410, &[__l as u64], &[]).1
                                    };
                                        let __t210: i32 = d0;
                                        {
                                        let _ = m.call(0x22e610, &[rt::sx(__t207), __t208 as i64 as u64, __t210 as i64 as u64], &[__t209]);
                                    }
                                    };
                                }
                                2i32 => {
                                    {
                                        let __a = (fp + 0x10);
                                        let __v = {
                                        let __t211: u32 = this;
                                        let __t212: Ps2F32 = m.r_f32((fp + 0x10));
                                        let __t213: Ps2F32 = Ps2F32::from_i32(d2 as i32);
                                        let __t214: i32 = d3;
                                        m.call(0x22e3c0, &[rt::sx(__t211), __t214 as i64 as u64], &[__t212, __t213]).1
                                    };
                                        m.w_f32(__a, __v);
                                    }
                                    {
                                        let __t215: u32 = this;
                                        let __t216: i32 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                        let __t217: Ps2F32 = m.r_f32((fp + 0x10));
                                        let __t218: i32 = d0;
                                        {
                                        let _ = m.call(0x22e610, &[rt::sx(__t215), __t216 as i64 as u64, __t218 as i64 as u64], &[__t217]);
                                    }
                                    };
                                }
                                _ => {}
                            }
                        }
                        break 's1;
                    }
                }
                36u32 => {
                    {
                        code0 = { let __a = {
                            let __t219 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t220: u32 = m.r_u32(__t219);
                            {
                                let __a = __t219;
                                let __v = (m.r_u32(__t219)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t220
                        }; m.r_u32(__a) };
                        d0 = ((code0 & 0xffffu32) as i32);
                        d1 = ((code0.wrapping_shr(16u32) & 0xffffu32) as i32);
                        's2: {
                            match {
                                let __t221: u32 = this;
                                let __t222: u32 = (fp + 0);
                                let __t223: u32 = (fp + 0x10);
                                let __t224: i32 = d0;
                                (m.call(0x22e710, &[rt::sx(__t221), rt::sx(__t222), rt::sx(__t223), __t224 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d0 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d0 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        's2: {
                            match {
                                let __t225: u32 = this;
                                let __t226: u32 = (fp + 0);
                                let __t227: u32 = (fp + 0x10);
                                let __t228: i32 = d1;
                                (m.call(0x22e710, &[rt::sx(__t225), rt::sx(__t226), rt::sx(__t227), __t228 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d1 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d1 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        prog_id = ({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_program_id))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) } as i32);
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                            let __v = {
                            let __t229: u32 = this;
                            let __t230: u32 = (prog_id as u32);
                            let __t231: u32 = (d0 as u32);
                            let __t232: i32 = d1;
                            (m.call(0x22d690, &[rt::sx(__t229), rt::sx(__t230), rt::sx(__t231), __t232 as i64 as u64], &[]).0 as i32)
                        };
                            m.w_i32(__a, __v);
                        }
                        break 's1;
                    }
                }
                37u32 => {
                    {
                        prog_id = ({ let __a = {
                            let __t233 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t234: u32 = m.r_u32(__t233);
                            {
                                let __a = __t233;
                                let __v = (m.r_u32(__t233)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t234
                        }; m.r_u32(__a) } as i32);
                        code0 = { let __a = {
                            let __t235 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t236: u32 = m.r_u32(__t235);
                            {
                                let __a = __t235;
                                let __v = (m.r_u32(__t235)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t236
                        }; m.r_u32(__a) };
                        d0 = ((code0 & 0xffffu32) as i32);
                        d1 = ((code0.wrapping_shr(16u32) & 0xffffu32) as i32);
                        's2: {
                            match {
                                let __t237: u32 = this;
                                let __t238: u32 = (fp + 0);
                                let __t239: u32 = (fp + 0x10);
                                let __t240: i32 = d0;
                                (m.call(0x22e710, &[rt::sx(__t237), rt::sx(__t238), rt::sx(__t239), __t240 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d0 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d0 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        's2: {
                            match {
                                let __t241: u32 = this;
                                let __t242: u32 = (fp + 0);
                                let __t243: u32 = (fp + 0x10);
                                let __t244: i32 = d1;
                                (m.call(0x22e710, &[rt::sx(__t241), rt::sx(__t242), rt::sx(__t243), __t244 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d1 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d1 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                            let __v = {
                            let __t245: u32 = this;
                            let __t246: u32 = (prog_id as u32);
                            let __t247: u32 = (d0 as u32);
                            let __t248: i32 = d1;
                            (m.call(0x22d690, &[rt::sx(__t245), rt::sx(__t246), rt::sx(__t247), __t248 as i64 as u64], &[]).0 as i32)
                        };
                            m.w_i32(__a, __v);
                        }
                        break 's1;
                    }
                }
                38u32 => {
                    {
                        code0 = { let __a = {
                            let __t249 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t250: u32 = m.r_u32(__t249);
                            {
                                let __a = __t249;
                                let __v = (m.r_u32(__t249)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t250
                        }; m.r_u32(__a) };
                        d0 = ((code0 & 0xffffu32) as i32);
                        d1 = ((code0.wrapping_shr(16u32) & 0xffffu32) as i32);
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                            let __v = (if (rt::rem_u32({
                            {
                                let __a = 0x4ec270u32;
                                let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                m.w_u32(__a, __v);
                            }
                            let __t251: u32 = m.r_u32(0x4ec270u32);
                            __t251
                        }, (d1 as u32)) < (d0 as u32)) { 1i32 } else { 0i32 });
                            m.w_i32(__a, __v);
                        }
                        break 's1;
                    }
                }
                39u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t252 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t253: u32 = m.r_u32(__t252);
                            {
                                let __a = __t252;
                                let __v = (m.r_u32(__t252)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t253
                        }; m.r_u32(__a) } as i32);
                        prog_id = ({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_program_id))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) } as i32);
                        pTable_head = {
                            let __t254: u32 = this;
                            let __t255: u32 = (prog_id as u32);
                            let __t256: u32 = (d0 as u32);
                            (m.call(0x22d820, &[rt::sx(__t254), rt::sx(__t255), rt::sx(__t256)], &[]).0 as u32)
                        };
                        m.w_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                        if (pTable_head != 0) {
                            {
                                let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                let __v = {
                                let __t257: u32 = this;
                                let __t258: u32 = (prog_id as u32);
                                let __t259: u32 = (d0 as u32);
                                let __t261: i32 = (rt::rem_u32({
                                {
                                    let __a = 0x4ec270u32;
                                    let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                    m.w_u32(__a, __v);
                                }
                                let __t260: u32 = m.r_u32(0x4ec270u32);
                                __t260
                            }, (m.r_i32(pTable_head.wrapping_add(off!(EMC_DATA_TABLE_HEAD, size))) as u32)) as i32);
                                (m.call(0x22d690, &[rt::sx(__t257), rt::sx(__t258), rt::sx(__t259), __t261 as i64 as u64], &[]).0 as i32)
                            };
                                m.w_i32(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                40u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t262 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t263: u32 = m.r_u32(__t262);
                            {
                                let __a = __t262;
                                let __v = (m.r_u32(__t262)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t263
                        }; m.r_u32(__a) } as i32);
                        's2: {
                            match {
                                let __t264: u32 = this;
                                let __t265: u32 = (fp + 0);
                                let __t266: u32 = (fp + 0x10);
                                let __t267: i32 = d0;
                                (m.call(0x22e710, &[rt::sx(__t264), rt::sx(__t265), rt::sx(__t266), __t267 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d0 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d0 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        prog_id = ({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_program_id))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) } as i32);
                        pTable_head = {
                            let __t268: u32 = this;
                            let __t269: u32 = (prog_id as u32);
                            let __t270: u32 = (d0 as u32);
                            (m.call(0x22d820, &[rt::sx(__t268), rt::sx(__t269), rt::sx(__t270)], &[]).0 as u32)
                        };
                        m.w_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                        if (pTable_head != 0) {
                            {
                                let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                let __v = {
                                let __t271: u32 = this;
                                let __t272: u32 = (prog_id as u32);
                                let __t273: u32 = (d0 as u32);
                                let __t275: i32 = (rt::rem_u32({
                                {
                                    let __a = 0x4ec270u32;
                                    let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                    m.w_u32(__a, __v);
                                }
                                let __t274: u32 = m.r_u32(0x4ec270u32);
                                __t274
                            }, (m.r_i32(pTable_head.wrapping_add(off!(EMC_DATA_TABLE_HEAD, size))) as u32)) as i32);
                                (m.call(0x22d690, &[rt::sx(__t271), rt::sx(__t272), rt::sx(__t273), __t275 as i64 as u64], &[]).0 as i32)
                            };
                                m.w_i32(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                41u32 => {
                    {
                        prog_id = ({ let __a = {
                            let __t276 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t277: u32 = m.r_u32(__t276);
                            {
                                let __a = __t276;
                                let __v = (m.r_u32(__t276)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t277
                        }; m.r_u32(__a) } as i32);
                        d0 = ({ let __a = {
                            let __t278 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t279: u32 = m.r_u32(__t278);
                            {
                                let __a = __t278;
                                let __v = (m.r_u32(__t278)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t279
                        }; m.r_u32(__a) } as i32);
                        pTable_head = {
                            let __t280: u32 = this;
                            let __t281: u32 = (prog_id as u32);
                            let __t282: u32 = (d0 as u32);
                            (m.call(0x22d820, &[rt::sx(__t280), rt::sx(__t281), rt::sx(__t282)], &[]).0 as u32)
                        };
                        m.w_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                        if (pTable_head != 0) {
                            {
                                let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                let __v = {
                                let __t283: u32 = this;
                                let __t284: u32 = (prog_id as u32);
                                let __t285: u32 = (d0 as u32);
                                let __t287: i32 = (rt::rem_u32({
                                {
                                    let __a = 0x4ec270u32;
                                    let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                    m.w_u32(__a, __v);
                                }
                                let __t286: u32 = m.r_u32(0x4ec270u32);
                                __t286
                            }, (m.r_i32(pTable_head.wrapping_add(off!(EMC_DATA_TABLE_HEAD, size))) as u32)) as i32);
                                (m.call(0x22d690, &[rt::sx(__t283), rt::sx(__t284), rt::sx(__t285), __t287 as i64 as u64], &[]).0 as i32)
                            };
                                m.w_i32(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                42u32 => {
                    {
                        prog_id = ({ let __a = {
                            let __t288 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t289: u32 = m.r_u32(__t288);
                            {
                                let __a = __t288;
                                let __v = (m.r_u32(__t288)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t289
                        }; m.r_u32(__a) } as i32);
                        d0 = ({ let __a = {
                            let __t290 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t291: u32 = m.r_u32(__t290);
                            {
                                let __a = __t290;
                                let __v = (m.r_u32(__t290)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t291
                        }; m.r_u32(__a) } as i32);
                        's2: {
                            match {
                                let __t292: u32 = this;
                                let __t293: u32 = (fp + 0);
                                let __t294: u32 = (fp + 0x10);
                                let __t295: i32 = d0;
                                (m.call(0x22e710, &[rt::sx(__t292), rt::sx(__t293), rt::sx(__t294), __t295 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d0 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d0 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        pTable_head = {
                            let __t296: u32 = this;
                            let __t297: u32 = (prog_id as u32);
                            let __t298: u32 = (d0 as u32);
                            (m.call(0x22d820, &[rt::sx(__t296), rt::sx(__t297), rt::sx(__t298)], &[]).0 as u32)
                        };
                        m.w_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                        if (pTable_head != 0) {
                            {
                                let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                let __v = {
                                let __t299: u32 = this;
                                let __t300: u32 = (prog_id as u32);
                                let __t301: u32 = (d0 as u32);
                                let __t303: i32 = (rt::rem_u32({
                                {
                                    let __a = 0x4ec270u32;
                                    let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                    m.w_u32(__a, __v);
                                }
                                let __t302: u32 = m.r_u32(0x4ec270u32);
                                __t302
                            }, (m.r_i32(pTable_head.wrapping_add(off!(EMC_DATA_TABLE_HEAD, size))) as u32)) as i32);
                                (m.call(0x22d690, &[rt::sx(__t299), rt::sx(__t300), rt::sx(__t301), __t303 as i64 as u64], &[]).0 as i32)
                            };
                                m.w_i32(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                43u32 => {
                    {
                        prog_id = ({ let __a = {
                            let __t304 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t305: u32 = m.r_u32(__t304);
                            {
                                let __a = __t304;
                                let __v = (m.r_u32(__t304)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t305
                        }; m.r_u32(__a) } as i32);
                        d0 = ({ let __a = {
                            let __t306 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t307: u32 = m.r_u32(__t306);
                            {
                                let __a = __t306;
                                let __v = (m.r_u32(__t306)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t307
                        }; m.r_u32(__a) } as i32);
                        's2: {
                            match {
                                let __t308: u32 = this;
                                let __t309: u32 = (fp + 0);
                                let __t310: u32 = (fp + 0x10);
                                let __t311: i32 = prog_id;
                                (m.call(0x22e710, &[rt::sx(__t308), rt::sx(__t309), rt::sx(__t310), __t311 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    prog_id = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    prog_id = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        's2: {
                            match {
                                let __t312: u32 = this;
                                let __t313: u32 = (fp + 0);
                                let __t314: u32 = (fp + 0x10);
                                let __t315: i32 = d0;
                                (m.call(0x22e710, &[rt::sx(__t312), rt::sx(__t313), rt::sx(__t314), __t315 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d0 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d0 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        pTable_head = {
                            let __t316: u32 = this;
                            let __t317: u32 = (prog_id as u32);
                            let __t318: u32 = (d0 as u32);
                            (m.call(0x22d820, &[rt::sx(__t316), rt::sx(__t317), rt::sx(__t318)], &[]).0 as u32)
                        };
                        m.w_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                        if (pTable_head != 0) {
                            {
                                let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                                let __v = {
                                let __t319: u32 = this;
                                let __t320: u32 = (prog_id as u32);
                                let __t321: u32 = (d0 as u32);
                                let __t323: i32 = (rt::rem_u32({
                                {
                                    let __a = 0x4ec270u32;
                                    let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                    m.w_u32(__a, __v);
                                }
                                let __t322: u32 = m.r_u32(0x4ec270u32);
                                __t322
                            }, (m.r_i32(pTable_head.wrapping_add(off!(EMC_DATA_TABLE_HEAD, size))) as u32)) as i32);
                                (m.call(0x22d690, &[rt::sx(__t319), rt::sx(__t320), rt::sx(__t321), __t323 as i64 as u64], &[]).0 as i32)
                            };
                                m.w_i32(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                64u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t324 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t325: u32 = m.r_u32(__t324);
                            {
                                let __a = __t324;
                                let __v = (m.r_u32(__t324)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t325
                        }; m.r_u32(__a) } as i32);
                        prog_id = ({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_program_id))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) } as i32);
                        if ((prog_id as u32) == 0xffffffffu32) {
                            pCode_adr = m.r_u32((this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_code_adr))).wrapping_add(8));
                        } else {
                            pInfo = {
                                let __t326: u32 = 0x523bd0u32;
                                let __t327: u32 = (prog_id as u32);
                                (m.call(0x26b190, &[rt::sx(__t326), rt::sx(__t327)], &[]).0 as u32)
                            };
                            if (pInfo != 0) {
                                pCode_adr = m.r_u32((pInfo.wrapping_add(off!(EMC_INFO, pCode_adr))).wrapping_add(8));
                            } else {
                                pCode_adr = 0x0u32;
                            }
                        }
                        if (pCode_adr != 0) {
                            let _ = {
                                let __t328: u32 = this;
                                let __t329: u32 = pCode_adr;
                                let __t330: u32 = (prog_id as u32);
                                (m.call(0x22dce0, &[rt::sx(__t328), rt::sx(__t329), rt::sx(__t330)], &[]).0 as u32)
                            };
                            {
                                let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(0x70 /* EMC_THREAD_WORK::thread_id */)).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                                let __v = (d0 as u32);
                                m.w_u32(__a, __v);
                            }
                            end_status = {
                                let __t331: u32 = this;
                                (m.call(0x231480, &[rt::sx(__t331)], &[]).0 as i32)
                            };
                            if (m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_prog_break_flag))) != 0) {
                                {
                                    let __t332: u32 = this;
                                    {
                                    let _ = m.call(0x22dc50, &[rt::sx(__t332)], &[]);
                                }
                                };
                                end_status = 0i32;
                                stop_flag = 1i32;
                            } else {
                                if ((end_status == 1i32) || (end_status == 2i32)) {
                                    stop_flag = 1i32;
                                }
                            }
                        }
                        break 's1;
                    }
                }
                65u32 => {
                    {
                        d0 = {
                            let __t333: u32 = this;
                            (m.call(0x22d5c0, &[rt::sx(__t333)], &[]).0 as i32)
                        };
                        d1 = {
                            let __t334: u32 = this;
                            (m.call(0x22d5c0, &[rt::sx(__t334)], &[]).0 as i32)
                        };
                        if (d0 < 0i32) {
                            pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                            stop_flag = 1i32;
                            end_status = stop_flag;
                        } else {
                            pTh = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((d0 as u32).wrapping_mul(0xb4));
                        }
                        m.w_u32(pTh.wrapping_add(0xb0 /* EMC_THREAD_WORK::flow_no */), (d1 as u32));
                        {
                            let __t335: u32 = this;
                            let __t336: u32 = pTh;
                            {
                            let _ = m.call(0x22dc20, &[rt::sx(__t335), rt::sx(__t336)], &[]);
                        }
                        };
                        {
                            pW = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((m.r_i8(pTh.wrapping_add(off!(EMC_THREAD_WORK, id))) as u32).wrapping_mul(0xb4));
                            m.w_i8(pW.wrapping_add(off!(EMC_THREAD_WORK, status)), 0i8);
                            m.w_u32(pW.wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr)), 0x0u32);
                            m.w_i8((this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                        }
                        break 's1;
                    }
                }
                66u32 => {
                    {
                        code0 = { let __a = {
                            let __t337 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t338: u32 = m.r_u32(__t337);
                            {
                                let __a = __t337;
                                let __v = (m.r_u32(__t337)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t338
                        }; m.r_u32(__a) };
                        d0 = ((code0 & 0xffffu32) as i32);
                        d1 = ((code0.wrapping_shr(16u32) & 0xffffu32) as i32);
                        pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        if (d0 < 3i32) {
                            m.w_u8((pTh.wrapping_add(0xb1 /* EMC_THREAD_WORK::flow_step_rno0 */)).wrapping_add((d0 as u32)), (d1 as u8));
                            {
                                let __t339: u32 = this;
                                let __t340: u32 = pTh;
                                {
                                let _ = m.call(0x22dc20, &[rt::sx(__t339), rt::sx(__t340)], &[]);
                            }
                            };
                            {
                                pW_2 = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((m.r_i8(pTh.wrapping_add(off!(EMC_THREAD_WORK, id))) as u32).wrapping_mul(0xb4));
                                m.w_i8(pW_2.wrapping_add(off!(EMC_THREAD_WORK, status)), 0i8);
                                m.w_u32(pW_2.wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr)), 0x0u32);
                                m.w_i8((this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                            }
                        }
                        break 's1;
                    }
                }
                67u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t341 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t342: u32 = m.r_u32(__t341);
                            {
                                let __a = __t341;
                                let __v = (m.r_u32(__t341)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t342
                        }; m.r_u32(__a) } as i32);
                        pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        if (d0 < 3i32) {
                            {
                                let __t343 = (pTh.wrapping_add(0xb1 /* EMC_THREAD_WORK::flow_step_rno0 */)).wrapping_add((d0 as u32));
                                {
                                    let __a = __t343;
                                    let __v = ((m.r_u8(__t343) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            {
                                let __t344: u32 = this;
                                let __t345: u32 = pTh;
                                {
                                let _ = m.call(0x22dc20, &[rt::sx(__t344), rt::sx(__t345)], &[]);
                            }
                            };
                            {
                                pW_3 = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((m.r_i8(pTh.wrapping_add(off!(EMC_THREAD_WORK, id))) as u32).wrapping_mul(0xb4));
                                m.w_i8(pW_3.wrapping_add(off!(EMC_THREAD_WORK, status)), 0i8);
                                m.w_u32(pW_3.wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr)), 0x0u32);
                                m.w_i8((this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                            }
                        }
                        break 's1;
                    }
                }
                68u32 => {
                    {
                        prog_id = ({ let __a = {
                            let __t346 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t347: u32 = m.r_u32(__t346);
                            {
                                let __a = __t346;
                                let __v = (m.r_u32(__t346)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t347
                        }; m.r_u32(__a) } as i32);
                        d0 = ({ let __a = {
                            let __t348 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t349: u32 = m.r_u32(__t348);
                            {
                                let __a = __t348;
                                let __v = (m.r_u32(__t348)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t349
                        }; m.r_u32(__a) } as i32);
                        if ((prog_id as u32) == 0xffffffffu32) {
                            pCode_adr = m.r_u32((this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_code_adr))).wrapping_add(8));
                        } else {
                            pInfo_2 = {
                                let __t350: u32 = 0x523bd0u32;
                                let __t351: u32 = (prog_id as u32);
                                (m.call(0x26b190, &[rt::sx(__t350), rt::sx(__t351)], &[]).0 as u32)
                            };
                            if (pInfo_2 != 0) {
                                pCode_adr = m.r_u32((pInfo_2.wrapping_add(off!(EMC_INFO, pCode_adr))).wrapping_add(8));
                            } else {
                                pCode_adr = 0x0u32;
                            }
                        }
                        if (pCode_adr != 0) {
                            let _ = {
                                let __t352: u32 = this;
                                let __t353: u32 = pCode_adr;
                                let __t354: u32 = (prog_id as u32);
                                (m.call(0x22dce0, &[rt::sx(__t352), rt::sx(__t353), rt::sx(__t354)], &[]).0 as u32)
                            };
                            {
                                let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(0x70 /* EMC_THREAD_WORK::thread_id */)).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                                let __v = (d0 as u32);
                                m.w_u32(__a, __v);
                            }
                            end_status = {
                                let __t355: u32 = this;
                                (m.call(0x231480, &[rt::sx(__t355)], &[]).0 as i32)
                            };
                            if (m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_prog_break_flag))) != 0) {
                                {
                                    let __t356: u32 = this;
                                    {
                                    let _ = m.call(0x22dc50, &[rt::sx(__t356)], &[]);
                                }
                                };
                                end_status = 0i32;
                                stop_flag = 1i32;
                            } else {
                                if ((end_status == 1i32) || (end_status == 2i32)) {
                                    stop_flag = 1i32;
                                }
                            }
                        }
                        break 's1;
                    }
                }
                69u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t357 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t358: u32 = m.r_u32(__t357);
                            {
                                let __a = __t357;
                                let __v = (m.r_u32(__t357)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t358
                        }; m.r_u32(__a) } as i32);
                        resume_set_cancel = 1i32;
                        end_status = 1i32;
                        stop_flag = 1i32;
                        {
                            let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                            let __v = 1i8;
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                            let __v = { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) };
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, sleep_timer));
                            let __v = (d0 as i16);
                            m.w_i16(__a, __v);
                        }
                        break 's1;
                    }
                }
                70u32 | 71u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t359 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t360: u32 = m.r_u32(__t359);
                            {
                                let __a = __t359;
                                let __v = (m.r_u32(__t359)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t360
                        }; m.r_u32(__a) } as i32);
                        if (d0 == (-1i32)) {
                            d0 = (m.r_i16(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_run_thread))) as i32);
                        }
                        pTh = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((m.r_i16(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_run_thread))) as u32).wrapping_mul(0xb4));
                        if ((m.r_i16(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_run_thread))) as i32) != d0) {
                            m.w_i8(pTh.wrapping_add(off!(EMC_THREAD_WORK, status)), 2i8);
                            m.w_i16(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_run_thread)), (d0 as i16));
                            if ({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, id)); m.r_i8(__a) } != 0) {
                                if !(m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag))) != 0) {
                                    {
                                        let __a = pTh.wrapping_add(off!(EMC_THREAD_WORK, pResume_adr));
                                        let __v = { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) };
                                        m.w_u32(__a, __v);
                                    }
                                }
                                m.w_i8((this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                                resume_set_cancel = 1i32;
                                end_status = 2i32;
                                stop_flag = 1i32;
                            }
                            {
                                pNext = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((m.r_i16(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_run_thread))) as u32).wrapping_mul(0xb4));
                                if ((m.r_i8(pNext.wrapping_add(off!(EMC_THREAD_WORK, status))) as i32) == 2i32) {
                                    m.w_i8(pNext.wrapping_add(off!(EMC_THREAD_WORK, status)), 3i8);
                                    m.w_i8(pNext.wrapping_add(off!(EMC_THREAD_WORK, resume_flag)), 1i8);
                                    m.w_i8(pNext.wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                                }
                            }
                        }
                        m.w_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_chg_flag)), 1i8);
                        if (cmd == 71u32) {
                            pW_4 = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((d0 as u32).wrapping_mul(0xb4));
                            m.w_i8(pW_4.wrapping_add(off!(EMC_THREAD_WORK, status)), 0i8);
                            m.w_u32(pW_4.wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr)), 0x0u32);
                            m.w_i8((this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                            m.w_u32(pW_4.wrapping_add(0xb0 /* EMC_THREAD_WORK::flow_no */), 0u32);
                            m.w_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_chg_flag)), 2i8);
                        }
                        m.w_u32(this.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0u32);
                        break 's1;
                    }
                }
                72u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t361 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t362: u32 = m.r_u32(__t361);
                            {
                                let __a = __t361;
                                let __v = (m.r_u32(__t361)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t362
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t363 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t364: u32 = m.r_u32(__t363);
                            {
                                let __a = __t363;
                                let __v = (m.r_u32(__t363)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t364
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t365 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t366: u32 = m.r_u32(__t365);
                            {
                                let __a = __t365;
                                let __v = (m.r_u32(__t365)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t366
                        }; m.r_u32(__a) } as i32);
                        d3 = ({ let __a = {
                            let __t367 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t368: u32 = m.r_u32(__t367);
                            {
                                let __a = __t367;
                                let __v = (m.r_u32(__t367)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t368
                        }; m.r_u32(__a) } as i32);
                        d4 = ({ let __a = {
                            let __t369 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t370: u32 = m.r_u32(__t369);
                            {
                                let __a = __t369;
                                let __v = (m.r_u32(__t369)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t370
                        }; m.r_u32(__a) } as i32);
                        if (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpPreset_func_prog_adr))) != 0) {
                            let _ = {
                                let __t377: u32 = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpPreset_func_prog_adr)));
                                let __t371: u32 = this;
                                let __t372: i32 = d0;
                                let __t373: i32 = d1;
                                let __t374: i32 = d2;
                                let __t375: i32 = d3;
                                let __t376: i32 = d4;
                                (m.call_through(__t377, &[rt::sx(__t371), __t372 as i64 as u64, __t373 as i64 as u64, __t374 as i64 as u64, __t375 as i64 as u64, __t376 as i64 as u64], &[]).0 as i32)
                            };
                        }
                        break 's1;
                    }
                }
                96u32 => {
                    m.w_u8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_test_flag)), 0u8);
                }
                97u32 => {
                    {
                        let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_test_flag));
                        let __v = ({ let __a = {
                        let __t378 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                        let __t379: u32 = m.r_u32(__t378);
                        {
                            let __a = __t378;
                            let __v = (m.r_u32(__t378)).wrapping_add(4);
                            m.w_u32(__a, __v);
                        }
                        __t379
                    }; m.r_u32(__a) } as u8);
                        m.w_u8(__a, __v);
                    }
                }
                98u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t380 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t381: u32 = m.r_u32(__t380);
                            {
                                let __a = __t380;
                                let __v = (m.r_u32(__t380)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t381
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t382 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t383: u32 = m.r_u32(__t382);
                            {
                                let __a = __t382;
                                let __v = (m.r_u32(__t382)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t383
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t384 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t385: u32 = m.r_u32(__t384);
                            {
                                let __a = __t384;
                                let __v = (m.r_u32(__t384)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t385
                        }; m.r_u32(__a) } as i32);
                        d3 = ({ let __a = {
                            let __t386 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t387: u32 = m.r_u32(__t386);
                            {
                                let __a = __t386;
                                let __v = (m.r_u32(__t386)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t387
                        }; m.r_u32(__a) } as i32);
                        if (d0 < 0i32) {
                            pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        } else {
                            pTh = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((d0 as u32).wrapping_mul(0xb4));
                        }
                        if (((m.r_u8(pTh.wrapping_add(0xb0 /* EMC_THREAD_WORK::flow_no */)) as i32) < d1) || (d2 < (m.r_u8(pTh.wrapping_add(0xb0 /* EMC_THREAD_WORK::flow_no */)) as i32))) {
                            let _ = {
                                let __t388: u32 = this;
                                let __t389: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t388), __t389 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                99u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t390 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t391: u32 = m.r_u32(__t390);
                            {
                                let __a = __t390;
                                let __v = (m.r_u32(__t390)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t391
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t392 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t393: u32 = m.r_u32(__t392);
                            {
                                let __a = __t392;
                                let __v = (m.r_u32(__t392)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t393
                        }; m.r_u32(__a) } as i32);
                        d2 = ({ let __a = {
                            let __t394 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t395: u32 = m.r_u32(__t394);
                            {
                                let __a = __t394;
                                let __v = (m.r_u32(__t394)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t395
                        }; m.r_u32(__a) } as i32);
                        d3 = ({ let __a = {
                            let __t396 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t397: u32 = m.r_u32(__t396);
                            {
                                let __a = __t396;
                                let __v = (m.r_u32(__t396)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t397
                        }; m.r_u32(__a) } as i32);
                        if (d0 < 0i32) {
                            pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        } else {
                            pTh = (this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add((d0 as u32).wrapping_mul(0xb4));
                        }
                        if (((m.r_u8(pTh.wrapping_add(0xb0 /* EMC_THREAD_WORK::flow_no */)) as i32) >= d1) && ((m.r_u8(pTh.wrapping_add(0xb0 /* EMC_THREAD_WORK::flow_no */)) as i32) <= d2)) {
                            let _ = {
                                let __t398: u32 = this;
                                let __t399: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t398), __t399 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                128u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t400 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t401: u32 = m.r_u32(__t400);
                            {
                                let __a = __t400;
                                let __v = (m.r_u32(__t400)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t401
                        }; m.r_u32(__a) } as i32);
                        m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, be_flag)), 1i8);
                        code0 = { let __a = {
                            let __t402 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t403: u32 = m.r_u32(__t402);
                            {
                                let __a = __t402;
                                let __v = (m.r_u32(__t402)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t403
                        }; m.r_u32(__a) };
                        m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, group)), (code0 as u8));
                        m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, id)), (code0.wrapping_shr(8u32) as u8));
                        m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, type_)), (code0.wrapping_shr(16u32) as u8));
                        m.w_u8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, kind)), (code0.wrapping_shr(24u32) as u8));
                        {
                            let __a = pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, ctrl_type));
                            let __v = ({ let __a = {
                            let __t404 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t405: u32 = m.r_u32(__t404);
                            {
                                let __a = __t404;
                                let __v = (m.r_u32(__t404)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t405
                        }; m.r_u32(__a) } as i32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, ctrl_attr));
                            let __v = ({ let __a = {
                            let __t406 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t407: u32 = m.r_u32(__t406);
                            {
                                let __a = __t406;
                                let __v = (m.r_u32(__t406)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t407
                        }; m.r_u32(__a) } as i32);
                            m.w_i32(__a, __v);
                        }
                        code0 = { let __a = {
                            let __t408 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t409: u32 = m.r_u32(__t408);
                            {
                                let __a = __t408;
                                let __v = (m.r_u32(__t408)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t409
                        }; m.r_u32(__a) };
                        m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free0)), (code0 as i8));
                        m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free1)), (code0.wrapping_shr(8u32) as i8));
                        m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free2)), (code0.wrapping_shr(16u32) as i8));
                        m.w_i8((pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, free3)), (code0.wrapping_shr(24u32) as i8));
                        {
                            let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, pos_x));
                            let __v = Ps2F32::from_i32(({ let __a = {
                            let __t410 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t411: u32 = m.r_u32(__t410);
                            {
                                let __a = __t410;
                                let __v = (m.r_u32(__t410)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t411
                        }; m.r_u32(__a) } as i32) as i32);
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, pos_y));
                            let __v = Ps2F32::from_i32(({ let __a = {
                            let __t412 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t413: u32 = m.r_u32(__t412);
                            {
                                let __a = __t412;
                                let __v = (m.r_u32(__t412)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t413
                        }; m.r_u32(__a) } as i32) as i32);
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(off!(WORK_INIT_TBL, pos_z));
                            let __v = Ps2F32::from_i32(({ let __a = {
                            let __t414 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t415: u32 = m.r_u32(__t414);
                            {
                                let __a = __t414;
                                let __v = (m.r_u32(__t414)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t415
                        }; m.r_u32(__a) } as i32) as i32);
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = (pMdlset.wrapping_add(off!(EMC_WORK_INIT_TBL, core))).wrapping_add(0x18 /* WORK_INIT_TBL::dir */);
                            let __v = ({ let __a = {
                            let __t416 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t417: u32 = m.r_u32(__t416);
                            {
                                let __a = __t416;
                                let __v = (m.r_u32(__t416)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t417
                        }; m.r_u32(__a) } as i16);
                            m.w_i16(__a, __v);
                        }
                        pObj = {
                            let __t418: u32 = this;
                            let __t419: u32 = pMdlset;
                            (m.call(0x22dd60, &[rt::sx(__t418), rt::sx(__t419)], &[]).0 as u32)
                        };
                        if (((pObj != 0) && (d0 >= 0i32)) && (d0 < m.r_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_manage_work_num))))) {
                            if !({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_manage_work)))).wrapping_add((d0 as u32).wrapping_mul(4)); m.r_u32(__a) } != 0) {
                                {
                                    let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_manage_work)))).wrapping_add((d0 as u32).wrapping_mul(4));
                                    let __v = pObj;
                                    m.w_u32(__a, __v);
                                }
                            }
                        }
                        break 's1;
                    }
                }
                129u32 => {
                    d0 = ({ let __a = {
                        let __t420 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                        let __t421: u32 = m.r_u32(__t420);
                        {
                            let __a = __t420;
                            let __v = (m.r_u32(__t420)).wrapping_add(4);
                            m.w_u32(__a, __v);
                        }
                        __t421
                    }; m.r_u32(__a) } as i32);
                    let _ = {
                        let __t422: u32 = this;
                        let __t423: i32 = d0;
                        (m.call(0x22ded0, &[rt::sx(__t422), __t423 as i64 as u64], &[]).0 as u32)
                    };
                }
                130u32 => {
                    if ({
                        let __t424: u32 = 0x523230u32;
                        let __t425: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                        let __t426: u8 = 0u8;
                        (m.call(0x269370, &[rt::sx(__t424), __t426 as u64], &[__t425]).0 as i32)
                    } == 1i32) {
                        m.w_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 1i32);
                    } else {
                        m.w_i32(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg)), 0i32);
                    }
                }
                131u32 => {
                    {
                        {
                            let __a = (fp + 0x34);
                            let __v = {
                            let __t429: i32 = ({ let __a = {
                            let __t427 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t428: u32 = m.r_u32(__t427);
                            {
                                let __a = __t427;
                                let __v = (m.r_u32(__t427)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t428
                        }; m.r_u32(__a) } as i32);
                            emc_read_core_22e890__vu0inttofloat(m, __t429)
                        };
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = (fp + 0x34).wrapping_add(4);
                            let __v = Ps2F32::from_i32(({ let __a = {
                            let __t430 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t431: u32 = m.r_u32(__t430);
                            {
                                let __a = __t430;
                                let __v = (m.r_u32(__t430)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t431
                        }; m.r_u32(__a) } as i32) as i32);
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = (fp + 0x34).wrapping_add(8);
                            let __v = Ps2F32::from_i32(({ let __a = {
                            let __t432 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t433: u32 = m.r_u32(__t432);
                            {
                                let __a = __t432;
                                let __v = (m.r_u32(__t432)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t433
                        }; m.r_u32(__a) } as i32) as i32);
                            m.w_f32(__a, __v);
                        }
                        m.w_f32((fp + 0x34).wrapping_add(0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
                        d0 = ({ let __a = {
                            let __t434 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t435: u32 = m.r_u32(__t434);
                            {
                                let __a = __t434;
                                let __v = (m.r_u32(__t434)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t435
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t436 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t437: u32 = m.r_u32(__t436);
                            {
                                let __a = __t436;
                                let __v = (m.r_u32(__t436)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t437
                        }; m.r_u32(__a) } as i32);
                        let _ = {
                            let __t438: u32 = 0x523230u32;
                            let __t439: u32 = (fp + 0x34);
                            let __t440: i16 = (d0 as i16);
                            let __t441: i16 = (d1 as i16);
                            let __t442: Ps2F32 = Ps2F32::from_bits(0xbf800000) /* -1.0 */;
                            let __t443: u8 = 0u8;
                            (m.call(0x269270, &[rt::sx(__t438), rt::sx(__t439), __t440 as i64 as u64, __t441 as i64 as u64, __t443 as u64], &[__t442]).0 as i32)
                        };
                        break 's1;
                    }
                }
                132u32 => {
                    let _ = {
                        let __t444: u32 = 0x523230u32;
                        (m.call(0x269240, &[rt::sx(__t444)], &[]).0 as i32)
                    };
                }
                133u32 => {
                    d0 = ({ let __a = {
                        let __t445 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                        let __t446: u32 = m.r_u32(__t445);
                        {
                            let __a = __t445;
                            let __v = (m.r_u32(__t445)).wrapping_add(4);
                            m.w_u32(__a, __v);
                        }
                        __t446
                    }; m.r_u32(__a) } as i32);
                    if (d0 == 0i32) {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) & 0xfffeffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) & 0xfffdffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) & 0xffffbfffu32);
                            m.w_u32(__a, __v);
                        }
                    } else {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) & 0xfffeffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x20000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x4000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                134u32 => {
                    d0 = ({ let __a = {
                        let __t447 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                        let __t448: u32 = m.r_u32(__t447);
                        {
                            let __a = __t447;
                            let __v = (m.r_u32(__t447)).wrapping_add(4);
                            m.w_u32(__a, __v);
                        }
                        __t448
                    }; m.r_u32(__a) } as i32);
                    if (d0 == 0i32) {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x10000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) & 0xfffdffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) & 0xffffbfffu32);
                            m.w_u32(__a, __v);
                        }
                    } else {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x10000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x20000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x4000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                160u32 => {
                    {
                        resume_set_cancel = 1i32;
                        d3 = ({ let __a = {
                            let __t449 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t450: u32 = m.r_u32(__t449);
                            {
                                let __a = __t449;
                                let __v = (m.r_u32(__t449)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t450
                        }; m.r_u32(__a) } as i32);
                        pTh = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        result = 0i32;
                        if (((m.r_i8(pTh.wrapping_add(off!(EMC_THREAD_WORK, resume_flag))) != 0) && (m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag))) != 0)) && !(m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_rsv_set_flag))) != 0)) {
                            m.w_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag)), 0i8);
                            m.w_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_resume_break_flag)), 0i8);
                            m.w_i8((this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                        }
                        if (m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag))) != 0) {
                            result = 1i32;
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                                let __v = 1i8;
                                m.w_i8(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                                let __v = pCmd_adr;
                                m.w_u32(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, sleep_timer));
                                let __v = (-1i16);
                                m.w_i16(__a, __v);
                            }
                        } else {
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                                let __v = 0i8;
                                m.w_i8(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                                let __v = 0x0u32;
                                m.w_u32(__a, __v);
                            }
                            m.w_u32(this.wrapping_add(0x630 /* classEM_CTRLCODE::mTask_rno0 */), 0u32);
                        }
                        if !(result != 0) {
                            let _ = {
                                let __t451: u32 = this;
                                let __t452: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t451), __t452 as i64 as u64], &[]).0 as u32)
                            };
                            break 's1;
                        }
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_suspend_delay_adr));
                            let __v = ({ let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pCode_top_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add((d3 as u32));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_suspend_delay_depth));
                            let __v = ({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as i32);
                            m.w_i32(__a, __v);
                        }
                        break 's1;
                    }
                }
                161u32 => {
                    {
                        let __t453: u32 = this;
                        let __t454: u32 = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)));
                        {
                        let _ = m.call(0x22dc20, &[rt::sx(__t453), rt::sx(__t454)], &[]);
                    }
                    };
                    {
                        let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                        let __v = 0i8;
                        m.w_i8(__a, __v);
                    }
                    {
                        let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                        let __v = 0x0u32;
                        m.w_u32(__a, __v);
                    }
                    m.w_i8((this.wrapping_add(off!(classEM_CTRLCODE, mEmc_thread_work))).wrapping_add(off!(EMC_THREAD_WORK, mask_flag)), 0i8);
                }
                162u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t455 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t456: u32 = m.r_u32(__t455);
                            {
                                let __a = __t455;
                                let __v = (m.r_u32(__t455)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t456
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t457 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t458: u32 = m.r_u32(__t457);
                            {
                                let __a = __t457;
                                let __v = (m.r_u32(__t457)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t458
                        }; m.r_u32(__a) } as i32);
                        if !(m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_message_disable_flag))) != 0) {
                            if (d0 == 0i32) {
                                let _ = {
                                    let __t459: u32 = 0x4f0830u32;
                                    let __t460: i16 = (d1 as i16);
                                    let __t461: u8 = ((if (m.r_u8(0x55140fu32) != 0) { 4i32 } else { 1i32 }) as u8);
                                    let __t462: u32 = 0u32;
                                    (m.call(0x218760, &[rt::sx(__t459), __t460 as i64 as u64, __t461 as u64, rt::sx(__t462)], &[]).0 as i32)
                                };
                            } else {
                                let _ = {
                                    let __t463: u32 = 0x4f0830u32;
                                    let __t464: i16 = (d1 as i16);
                                    let __t465: u8 = ((if (m.r_u8(0x55140fu32) != 0) { 3i32 } else { 0i32 }) as u8);
                                    let __t466: u32 = 12u32;
                                    (m.call(0x218760, &[rt::sx(__t463), __t464 as i64 as u64, __t465 as u64, rt::sx(__t466)], &[]).0 as i32)
                                };
                            }
                            resume_set_cancel = 1i32;
                            end_status = 1i32;
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                                let __v = 1i8;
                                m.w_i8(__a, __v);
                            }
                            stop_flag = 1i32;
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                                let __v = { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) };
                                m.w_u32(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, sleep_timer));
                                let __v = 1i16;
                                m.w_i16(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                163u32 => {
                    {
                        d1 = ({ let __a = {
                            let __t467 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t468: u32 = m.r_u32(__t467);
                            {
                                let __a = __t467;
                                let __v = (m.r_u32(__t467)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t468
                        }; m.r_u32(__a) } as i32);
                        d0 = ({ let __a = {
                            let __t469 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t470: u32 = m.r_u32(__t469);
                            {
                                let __a = __t469;
                                let __v = (m.r_u32(__t469)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t470
                        }; m.r_u32(__a) } as i32);
                        if (m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_message_disable_flag))) != 0) {
                            result = 1i32;
                        } else {
                            if (d1 == 0i32) {
                                result = (if (m.r_i16(0x4f5742u32) != 0) { 0i32 } else { 1i32 });
                            } else {
                                result = (if (m.r_i16(0x4f5742u32) != 0) { 0i32 } else { 1i32 });
                            }
                        }
                        if !(result != 0) {
                            let _ = {
                                let __t471: u32 = this;
                                let __t472: i32 = d0;
                                (m.call(0x22dca0, &[rt::sx(__t471), __t472 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                164u32 => {
                    {
                        d1 = ({ let __a = {
                            let __t473 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t474: u32 = m.r_u32(__t473);
                            {
                                let __a = __t473;
                                let __v = (m.r_u32(__t473)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t474
                        }; m.r_u32(__a) } as i32);
                        if (m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_message_disable_flag))) != 0) {
                            result = 1i32;
                        } else {
                            if (d1 == 0i32) {
                                result = (if (m.r_i16(0x4f5742u32) != 0) { 0i32 } else { 1i32 });
                            } else {
                                result = (if (m.r_i16(0x4f5742u32) != 0) { 0i32 } else { 1i32 });
                            }
                        }
                        if !(result != 0) {
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                                let __v = 1i8;
                                m.w_i8(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                                let __v = pCmd_adr;
                                m.w_u32(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, sleep_timer));
                                let __v = (-1i16);
                                m.w_i16(__a, __v);
                            }
                            {
                                let __a = this.wrapping_add(off!(classEM_CTRLCODE, mpEmc_suspend_delay_adr));
                                let __v = { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pCode_top_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) };
                                m.w_u32(__a, __v);
                            }
                            {
                                let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_suspend_delay_depth));
                                let __v = ({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as i32);
                                m.w_i32(__a, __v);
                            }
                        } else {
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                                let __v = 0i8;
                                m.w_i8(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                                let __v = 0x0u32;
                                m.w_u32(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                165u32 => {
                    {
                        d0 = ({ let __a = {
                            let __t475 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t476: u32 = m.r_u32(__t475);
                            {
                                let __a = __t475;
                                let __v = (m.r_u32(__t475)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t476
                        }; m.r_u32(__a) } as i32);
                        d1 = ({ let __a = {
                            let __t477 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t478: u32 = m.r_u32(__t477);
                            {
                                let __a = __t477;
                                let __v = (m.r_u32(__t477)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t478
                        }; m.r_u32(__a) } as i32);
                        's2: {
                            match {
                                let __t479: u32 = this;
                                let __t480: u32 = (fp + 0);
                                let __t481: u32 = (fp + 0x10);
                                let __t482: i32 = d1;
                                (m.call(0x22e710, &[rt::sx(__t479), rt::sx(__t480), rt::sx(__t481), __t482 as i64 as u64], &[]).0 as i32)
                            } {
                                1i32 => {
                                    d2 = (m.r_i64((fp + 0)) as i32);
                                }
                                2i32 => {
                                    d2 = (m.r_f32((fp + 0x10)).to_i32() as i32);
                                }
                                _ => {}
                            }
                        }
                        if !(m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_message_disable_flag))) != 0) {
                            if (d0 == 0i32) {
                                let _ = {
                                    let __t483: u32 = 0x4f0830u32;
                                    let __t484: i16 = (d2 as i16);
                                    let __t485: u8 = ((if (m.r_u8(0x55140fu32) != 0) { 4i32 } else { 1i32 }) as u8);
                                    let __t486: u32 = 0u32;
                                    (m.call(0x218760, &[rt::sx(__t483), __t484 as i64 as u64, __t485 as u64, rt::sx(__t486)], &[]).0 as i32)
                                };
                            } else {
                                let _ = {
                                    let __t487: u32 = 0x4f0830u32;
                                    let __t488: i16 = (d2 as i16);
                                    let __t489: u8 = ((if (m.r_u8(0x55140fu32) != 0) { 3i32 } else { 0i32 }) as u8);
                                    let __t490: u32 = 12u32;
                                    (m.call(0x218760, &[rt::sx(__t487), __t488 as i64 as u64, __t489 as u64, rt::sx(__t490)], &[]).0 as i32)
                                };
                            }
                            resume_set_cancel = 1i32;
                            end_status = 1i32;
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, status));
                                let __v = 1i8;
                                m.w_i8(__a, __v);
                            }
                            stop_flag = 1i32;
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pSleep_adr));
                                let __v = { let __a = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4)); m.r_u32(__a) };
                                m.w_u32(__a, __v);
                            }
                            {
                                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, sleep_timer));
                                let __v = 1i16;
                                m.w_i16(__a, __v);
                            }
                        }
                        break 's1;
                    }
                }
                166u32 => {
                    d0 = ({ let __a = {
                        let __t491 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                        let __t492: u32 = m.r_u32(__t491);
                        {
                            let __a = __t491;
                            let __v = (m.r_u32(__t491)).wrapping_add(4);
                            m.w_u32(__a, __v);
                        }
                        __t492
                    }; m.r_u32(__a) } as i32);
                    {
                        let __a = this.wrapping_add(off!(classEM_CTRLCODE, mEmc_result_reg));
                        let __v = (m.r_u8(0x552508u32.wrapping_add((d0 as u32))) as i32);
                        m.w_i32(__a, __v);
                    }
                }
                167u32 => {
                    {
                        d0 = {
                            let __t493: u32 = this;
                            (m.call(0x22d5c0, &[rt::sx(__t493)], &[]).0 as i32)
                        };
                        d1 = ({ let __a = {
                            let __t494 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t495: u32 = m.r_u32(__t494);
                            {
                                let __a = __t494;
                                let __v = (m.r_u32(__t494)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t495
                        }; m.r_u32(__a) } as i32);
                        if (d1 != 0) {
                            {
                                let __t496 = 0x552230u32.wrapping_add(((d0 as u32).wrapping_shr(5u32)).wrapping_mul(4));
                                {
                                    let __a = __t496;
                                    let __v = (m.r_u32(__t496) | (1i32.wrapping_shl(((d0 & 31i32) as u32)) as u32));
                                    m.w_u32(__a, __v);
                                }
                            }
                        } else {
                            {
                                let __t497 = 0x552230u32.wrapping_add(((d0 as u32).wrapping_shr(5u32)).wrapping_mul(4));
                                {
                                    let __a = __t497;
                                    let __v = (m.r_u32(__t497) & (!(1i32.wrapping_shl(((d0 & 31i32) as u32))) as u32));
                                    m.w_u32(__a, __v);
                                }
                            }
                        }
                        break 's1;
                    }
                }
                168u32 => {
                    {
                        not_flag = { let __a = {
                            let __t498 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t499: u32 = m.r_u32(__t498);
                            {
                                let __a = __t498;
                                let __v = (m.r_u32(__t498)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t499
                        }; m.r_u32(__a) };
                        d4 = {
                            let __t500: u32 = this;
                            (m.call(0x22d5c0, &[rt::sx(__t500)], &[]).0 as i32)
                        };
                        d3 = ({ let __a = {
                            let __t501 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t502: u32 = m.r_u32(__t501);
                            {
                                let __a = __t501;
                                let __v = (m.r_u32(__t501)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t502
                        }; m.r_u32(__a) } as i32);
                        pCode_adr = 0x552230u32.wrapping_add(((d4 as u32).wrapping_shr(5u32)).wrapping_mul(4));
                        result = (if ((m.r_u32(pCode_adr) & 1u32.wrapping_shl(((d4 & 31i32) as u32))) != 0) { 1i32 } else { 0i32 });
                        if !(((result as u32) ^ not_flag) != 0) {
                            let _ = {
                                let __t503: u32 = this;
                                let __t504: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t503), __t504 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                169u32 => {
                    {
                        not_flag = { let __a = {
                            let __t505 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t506: u32 = m.r_u32(__t505);
                            {
                                let __a = __t505;
                                let __v = (m.r_u32(__t505)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t506
                        }; m.r_u32(__a) };
                        d4 = {
                            let __t507: u32 = this;
                            (m.call(0x22d5c0, &[rt::sx(__t507)], &[]).0 as i32)
                        };
                        d3 = ({ let __a = {
                            let __t508 = ((m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pRead_adr))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, read_depth)); m.r_i8(__a) } as u32).wrapping_mul(4));
                            let __t509: u32 = m.r_u32(__t508);
                            {
                                let __a = __t508;
                                let __v = (m.r_u32(__t508)).wrapping_add(4);
                                m.w_u32(__a, __v);
                            }
                            __t509
                        }; m.r_u32(__a) } as i32);
                        pCode_adr = 0x552548u32.wrapping_add(((d4 as u32).wrapping_shr(5u32)).wrapping_mul(4));
                        result = (if ((m.r_u32(pCode_adr) & 1u32.wrapping_shl(((d4 & 31i32) as u32))) != 0) { 1i32 } else { 0i32 });
                        if !(((result as u32) ^ not_flag) != 0) {
                            let _ = {
                                let __t510: u32 = this;
                                let __t511: i32 = d3;
                                (m.call(0x22dca0, &[rt::sx(__t510), __t511 as i64 as u64], &[]).0 as u32)
                            };
                        }
                        break 's1;
                    }
                }
                _ => {
                    if (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCmd_prog_adr))) != 0) {
                        end_status = {
                            let __t514: u32 = m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCmd_prog_adr)));
                            let __t512: u32 = this;
                            let __t513: u32 = cmd;
                            (m.call_through(__t514, &[rt::sx(__t512), rt::sx(__t513)], &[]).0 as i32)
                        };
                        if (end_status != 0) {
                            stop_flag = 1i32;
                        }
                    }
                }
            }
        }
        if (!(resume_set_cancel != 0) && !(m.r_i8(this.wrapping_add(off!(classEM_CTRLCODE, mEmc_task_wait_flag))) != 0)) {
            {
                let __a = (m.r_u32(this.wrapping_add(off!(classEM_CTRLCODE, mpCurrent_thread)))).wrapping_add(off!(EMC_THREAD_WORK, pResume_adr));
                let __v = pCmd_adr;
                m.w_u32(__a, __v);
            }
        }
    }
    {
        let __r = end_status;
        m.leave(fp);
        return __r;
    }
}

/// `Vu0IntToFloat`: retail inline assembly, ported in `vu0lib`.
fn emc_read_core_22e890__vu0inttofloat(m: &mut Mem<'_>, p0: i32) -> Ps2F32 {
    crate::vu0lib::vu0_int_to_float(m, p0)
}

pub(super) fn run_22e890(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(emc_read_core_22e890_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32), Ps2F32::ZERO)
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::EMC_DATA_TABLE_HEAD, size) == 0x4);
    assert!(core::mem::offset_of!(sor_types::EMC_INFO, pCode_adr) == 0x14);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, data_no) == 0x90);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, mask_flag) == 0x2);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, pCode_top_adr) == 0x8);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, pRead_adr) == 0x28);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, pResume_adr) == 0x4c);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, pSleep_adr) == 0x48);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, read_depth) == 0x5);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, read_program_id) == 0x50);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, resume_flag) == 0x1);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, sleep_timer) == 0x6);
    assert!(core::mem::offset_of!(sor_types::EMC_THREAD_WORK, status) == 0x4);
    assert!(core::mem::offset_of!(sor_types::EMC_WORK_INIT_TBL, core) == 0x0);
    assert!(core::mem::offset_of!(sor_types::EMC_WORK_INIT_TBL, ctrl_attr) == 0x20);
    assert!(core::mem::offset_of!(sor_types::EMC_WORK_INIT_TBL, ctrl_type) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::WORK_INIT_TBL, be_flag) == 0x0);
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
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_manage_work_num) == 0x5dc);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_message_disable_flag) == 0x637);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_prog_break_flag) == 0x636);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_result_reg) == 0x5d4);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_rsv_set_flag) == 0x63b);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_run_thread) == 0x5c8);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_suspend_delay_depth) == 0x5d0);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_task_resume_break_flag) == 0x635);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_task_wait_flag) == 0x634);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_test_flag) == 0x5ca);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_thread_chg_flag) == 0x5cb);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mEmc_thread_work) == 0x24);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mFunc_result_reg) == 0x5da);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mWatch_func_result_reg) == 0x5d8);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpCmd_prog_adr) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpCurrent_thread) == 0x5c4);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpEmc_code_adr) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpEmc_manage_work) == 0x5e0);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpEmc_suspend_delay_adr) == 0x5cc);
    assert!(core::mem::offset_of!(sor_types::classEM_CTRLCODE, mpPreset_func_prog_adr) == 0x10);
};


/// `classEM_CTRLCODE::value_calc` at `0x22e4b0` (348 bytes), from `c_em_ctrlcode/22e4b0_value_calc_lli.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn value_calc_22e4b0(g: &mut dyn Guest, this: u32, v0: i64, v1: i64, ope: i32) -> i32 {
    let mut m = Mem::new(g);
    value_calc_22e4b0_body(&mut m, this, v0, v1, ope)
}

fn value_calc_22e4b0_body(m: &mut Mem<'_>, this: u32, mut v0: i64, mut v1: i64, mut ope: i32) -> i32 {
    's0: {
        match ope {
            0i32 => {
                return (v0.wrapping_add(v1) as i32);
            }
            1i32 => {
                return (v0.wrapping_sub(v1) as i32);
            }
            2i32 => {
                return ({
                    let __x = (v0) as u64;
                    let __y = (v1) as u64;
                    m.call(0x129ae0, &[__x, __y], &[]).0 as i64
                } as i32);
            }
            3i32 => {
                return ({
                    let __x = (v0) as u64;
                    let __y = (v1) as u64;
                    m.call(0x129b58, &[__x, __y], &[]).0 as i64
                } as i32);
            }
            4i32 => {
                return ((v0 & v1) as i32);
            }
            5i32 => {
                return ((v0 | v1) as i32);
            }
            6i32 => {
                return ((v0 ^ v1) as i32);
            }
            7i32 => {
                return (!v0 as i32);
            }
            8i32 => {
                return ((v0 & !v1) as i32);
            }
            9i32 => {
                v0 = (if (v0 < 0i64) { v0.wrapping_neg() } else { v0 });
                return (v0 as i32);
            }
            10i32 => {
                return ({
                    let __x = ({
                    let __x = (v0) as u64;
                    let __y = (v1) as u64;
                    m.call(0x129ae0, &[__x, __y], &[]).0 as i64
                }) as u64;
                    let __y = (100i64) as u64;
                    m.call(0x129b58, &[__x, __y], &[]).0 as i64
                } as i32);
            }
            11i32 => {
                return ({
                    let __x = ({
                    let __x = (v0) as u64;
                    let __y = (100i64.wrapping_sub(v1)) as u64;
                    m.call(0x129ae0, &[__x, __y], &[]).0 as i64
                }) as u64;
                    let __y = (100i64) as u64;
                    m.call(0x129b58, &[__x, __y], &[]).0 as i64
                } as i32);
            }
            _ => {}
        }
    }
    return 0i32;
}

pub(super) fn run_22e4b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(value_calc_22e4b0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i64, rt_arg(int, 2) as i64, rt_arg(int, 3) as i32) as u32), Ps2F32::ZERO)
}

