//! Draft translations of `emc_env_func` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Emc_env_damage_target_search` at `0x28ffc0` (456 bytes), from `emc_env_func/28ffc0_Emc_env_damage_target_search.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn emc_env_damage_target_search_28ffc0(g: &mut dyn Guest, pCtrl: u32) -> i32 {
    let mut m = Mem::new(g);
    emc_env_damage_target_search_28ffc0_body(&mut m, pCtrl)
}

fn emc_env_damage_target_search_28ffc0_body(m: &mut Mem<'_>, mut pCtrl: u32) -> i32 {
    let mut flag: i32 = 0i32;
    let mut pEm: u32 = 0u32;
    let mut pTg: u32 = 0u32;
    flag = 0i32;
    's0: {
        match (m.r_i8(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mCtrl_env_type))) as i32) {
            0i32 => {
                flag = 0i32;
            }
            1i32 => {
                pEm = m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpCtrl_env_class)));
                flag = ({
                    let __a = pEm.wrapping_add(0x71c /* classCHARACTER::mDamage_flag */);
                    m.r_u8(__a)
                } as i32);
                if (flag == 0i32) {
                    break 's0;
                }
                {
                    let __a = pEm.wrapping_add(0x71c /* classCHARACTER::mDamage_flag */);
                    let __v = 0u8;
                    m.w_u8(__a, __v);
                }
                pTg = {
                    let __a = pEm.wrapping_add(off!(classCHARACTER, mpDamage_parent));
                    m.r_u32(__a)
                };
                if ((pTg as u32) != 0u32) {
                    if ((m.r_u8(pTg.wrapping_add(1 /* classCHARACTER::mGroup */)) as i32)
                        != ({
                            let __a = pEm.wrapping_add(
                                0x752, /* classCHARACTER::mDamage_target_group */
                            );
                            m.r_u8(__a)
                        } as i32))
                    {
                        return flag;
                    }
                    's1: {
                        let __entry: usize = match ({
                            let __a = pEm.wrapping_add(
                                0x752, /* classCHARACTER::mDamage_target_group */
                            );
                            m.r_u8(__a)
                        } as i32)
                        {
                            4i32 => 0,
                            2i32 | 1i32 => 1,
                            0i32 => 2,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            if (m.r_i8(
                                pCtrl.wrapping_add(off!(classEM_CONTROLLER, mPl_protect_flag)),
                            ) != 0)
                            {
                                break 's1;
                            }
                            {
                                let __t1 = pCtrl
                                    .wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                                {
                                    let __a = __t1;
                                    let __v = (((m.r_u16(__t1) as i32) | 16i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                            if (((m.r_u16(
                                pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag)),
                            ) as i32)
                                & 16i32)
                                != 0)
                            {
                                break 's1;
                            }
                            {
                                let __t2 =
                                    pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                {
                                    let __a = __t2;
                                    let __v = (((m.r_u16(__t2) as i32) | 16i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                            {
                                let __t3: u32 = pCtrl
                                    .wrapping_add(off!(classEM_CONTROLLER, mDamage_pos_target));
                                let __t4: u32 =
                                    pTg.wrapping_add(0x90 /* classCHARACTER::mPos */);
                                emc_env_damage_target_search_28ffc0__scevu0copyvector(m, __t3, __t4)
                            };
                            break 's1;
                        }
                        if __entry <= 1 {
                            if (m.r_i8(
                                pCtrl.wrapping_add(off!(classEM_CONTROLLER, mPl_protect_flag)),
                            ) != 0)
                            {
                                break 's1;
                            }
                        }
                        if __entry <= 2 {
                            if ((pEm as u32) == (pTg as u32)) {
                                break 's1;
                            }
                            if !((({
                                let __a =
                                    pEm.wrapping_add(off!(classCHARACTER, mTarget_char_group));
                                m.r_u8(__a)
                            } as i32)
                                & 1i32.wrapping_shl(
                                    (m.r_u8(pTg.wrapping_add(off!(classCHARACTER, mChar_group)))
                                        as u32),
                                ))
                                != 0)
                            {
                                break 's1;
                            }
                            {
                                let __t5 = pCtrl
                                    .wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                                {
                                    let __a = __t5;
                                    let __v = (((m.r_u16(__t5) as i32) | 4i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                            if (((m.r_u16(
                                pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag)),
                            ) as i32)
                                & 4i32)
                                != 0)
                            {
                                break 's1;
                            }
                            {
                                let __t6 =
                                    pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                                {
                                    let __a = __t6;
                                    let __v = (((m.r_u16(__t6) as i32) | 4i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                            m.w_u32(
                                pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpDamage_target)),
                                pTg,
                            );
                            break 's1;
                        }
                    }
                    if (((m.r_u32(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpDamage_target)))
                        as u32)
                        != 0u32)
                        && (({
                            let __a = (m.r_u32(
                                pCtrl.wrapping_add(off!(classEM_CONTROLLER, mpDamage_target)),
                            ))
                            .wrapping_add(1 /* classCHARACTER::mGroup */);
                            m.r_u8(__a)
                        } as i32)
                            == 8i32))
                    {
                        {
                            let __t7: u32 = 0x4a0490u32;
                            {
                                let _ = m.call(0x126f60, &[rt::sx(__t7)], &[]);
                            }
                        };
                    }
                } else {
                    {
                        let __t8 =
                            pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_detect_flag));
                        {
                            let __a = __t8;
                            let __v = (((m.r_u16(__t8) as i32) | 16i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    if (((m.r_u16(pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_lock_flag)))
                        as i32)
                        & 16i32)
                        != 0)
                    {
                        break 's0;
                    }
                    {
                        let __t9 = pCtrl.wrapping_add(off!(classEM_CONTROLLER, mTarget_set_flag));
                        {
                            let __a = __t9;
                            let __v = (((m.r_u16(__t9) as i32) | 16i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    {
                        let __t10: u32 =
                            pCtrl.wrapping_add(off!(classEM_CONTROLLER, mDamage_pos_target));
                        let __t11: u32 =
                            pEm.wrapping_add(0x7b0 /* classCHARACTER::mDamage_pos_keep */);
                        emc_env_damage_target_search_28ffc0__scevu0copyvector(m, __t10, __t11)
                    };
                }
            }
            _ => {}
        }
    }
    return flag;
}

fn emc_env_damage_target_search_28ffc0__scevu0copyvector(
    m: &mut Mem<'_>,
    mut v0: u32,
    mut v1: u32,
) {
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

pub(super) fn run_28ffc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(emc_env_damage_target_search_28ffc0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mChar_group) == 0x450);
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mTarget_char_group) == 0x452);
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mpDamage_parent) == 0x478);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mCtrl_env_type) == 0x63c);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mDamage_pos_target) == 0x6c0);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mPl_protect_flag) == 0xba9);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_detect_flag) == 0x706);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_lock_flag) == 0x708);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mTarget_set_flag) == 0x704);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpCtrl_env_class) == 0x640);
    assert!(core::mem::offset_of!(sor_types::classEM_CONTROLLER, mpDamage_target) == 0x6ac);
};
