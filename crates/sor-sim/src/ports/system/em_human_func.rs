//! Draft translations of `em_human_func` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Human_move_myself` at `0x256160` (288 bytes), from `em_human_func/256160_Human_move_myself.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - calls through a pointer: argument registers the declared type does not use are passed through from this function's own arguments, as the original leaves them
pub fn human_move_myself_256160(g: &mut dyn Guest, pEm: u32) {
    let mut m = Mem::new(g);
    human_move_myself_256160_body(&mut m, pEm)
}

fn human_move_myself_256160_body(m: &mut Mem<'_>, mut pEm: u32) {
    let mut pCtrl: u32 = 0u32;
    pCtrl = {
        let __a = pEm.wrapping_add(0xa00 /* classEMNPC_EX::mpCtrl */);
        m.r_u32(__a)
    };
    m.w_u8(
        pCtrl.wrapping_add(0x63f /* classEM_CONTROLLER::mMyself */),
        1u8,
    );
    {
        let __t1: u32 = pCtrl;
        {
            let _ = m.call(0x237470, &[rt::sx(__t1)], &[]);
        }
    };
    {
        let __t2: u32 = pCtrl;
        {
            let _ = m.call(0x231720, &[rt::sx(__t2)], &[]);
        }
    };
    {
        let __t3: u32 = pCtrl;
        {
            let _ = m.call(0x237430, &[rt::sx(__t3)], &[]);
        }
    };
    if ((m.r_u32(pCtrl.wrapping_add(0x69c /* classEM_CONTROLLER::mpCharacter_target */)) != 0)
        && !((({
            let __a = m.r_u32(pCtrl.wrapping_add(0x69c /* classEM_CONTROLLER::mpCharacter_target */)) /* OBJ_TARGET::mFlag */;
            m.r_u8(__a)
        } as i32)
            & 8i32)
            != 0))
    {
        {
            let __a = pEm.wrapping_add(0x514 /* classEMNPC_CORE::mpTarget */);
            let __v =
                m.r_u32(pCtrl.wrapping_add(0x69c /* classEM_CONTROLLER::mpCharacter_target */));
            m.w_u32(__a, __v);
        }
    } else {
        {
            let __a = pEm.wrapping_add(0x514 /* classEMNPC_CORE::mpTarget */);
            let __v = 0x0u32;
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = pEm.wrapping_add(0x77a /* classEMNPC_CORE::m77a */);
        let __v = m.r_i8(pCtrl.wrapping_add(0x813 /* classEM_CONTROLLER::m813 */));
        m.w_i8(__a, __v);
    }
    {
        let __a = pEm.wrapping_add(0x7c2 /* classEMNPC_CORE::m7c2 */);
        let __v = m.r_i16(pCtrl.wrapping_add(0xba2 /* classEM_CONTROLLER::mba2 */));
        m.w_i16(__a, __v);
    }
    if ({
        let __a = pEm.wrapping_add(0xa04 /* classEMNPC_EX::mpPre_move */);
        m.r_u32(__a)
    } != 0)
    {
        {
            let __t5: u32 = {
                let __a = pEm.wrapping_add(0xa04 /* classEMNPC_EX::mpPre_move */);
                m.r_u32(__a)
            };
            let __t4: u32 = pEm;
            {
                let _ = m.call_through(__t5, &[rt::sx(__t4)], &[]);
            }
        };
    }
    if !({
        let __a = pEm.wrapping_add(0xa14 /* classEMNPC_EX::mpMove */);
        m.r_u32(__a)
    } != 0)
    {
        if ({
            let __a = pEm.wrapping_add(0xa00 /* classEMNPC_EX::mpCtrl */);
            m.r_u32(__a)
        } != 0)
        {
            {
                let __t8: u32 = {
                    let __a = 0x458ff0u32.wrapping_add(
                        ({
                            let __a = ({
                                let __a = pEm.wrapping_add(0xa00 /* classEMNPC_EX::mpCtrl */);
                                m.r_u32(__a)
                            })
                            .wrapping_add(0x62c /* classEM_CONTROLLER::mTask_no */);
                            m.r_i32(__a)
                        } as u32)
                            .wrapping_mul(4),
                    );
                    m.r_u32(__a)
                };
                let __t6: u32 = pEm;
                let __t7: u32 = {
                    let __a = pEm.wrapping_add(0xa00 /* classEMNPC_EX::mpCtrl */);
                    m.r_u32(__a)
                };
                {
                    let _ = m.call_through(__t8, &[rt::sx(__t6), rt::sx(__t7)], &[]);
                }
            };
            if ({
                let __a = pEm.wrapping_add(0xa1c /* classEMNPC_EX::mpMot_func */);
                m.r_u32(__a)
            } != 0)
            {
                {
                    let __t13: u32 = {
                        let __a = pEm.wrapping_add(0xa1c /* classEMNPC_EX::mpMot_func */);
                        m.r_u32(__a)
                    };
                    let __t9: u32 = pEm;
                    let __t12: u8 = ({
                        let __t10: u32 = {
                            let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMot */);
                            m.r_u32(__a)
                        };
                        let __t11: u32 = 0u32;
                        (m.call(0x23e590, &[rt::sx(__t10), rt::sx(__t11)], &[]).0 as i32)
                    } as u8);
                    {
                        let _ = m.call_through(__t13, &[rt::sx(__t9), __t12 as u64], &[]);
                    }
                };
            }
        }
    } else {
        {
            let __t15: u32 = {
                let __a = pEm.wrapping_add(0xa14 /* classEMNPC_EX::mpMove */);
                m.r_u32(__a)
            };
            let __t14: u32 = pEm;
            {
                let _ = m.call_through(__t15, &[rt::sx(__t14)], &[]);
            }
        };
    }
    {
        let __t16: u32 = pEm;
        let __t17: u32 = m.r_u32(pCtrl.wrapping_add(0xb98 /* classEM_CONTROLLER::mpIndicate */));
        {
            let _ = m.call(0x245460, &[rt::sx(__t16), rt::sx(__t17)], &[]);
        }
    };
}

pub(super) fn run_256160(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        human_move_myself_256160_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}
