//! Draft translations of `c_em_controller` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classEM_CONTROLLER::prepare` at `0x237470` (604 bytes), from `c_em_controller/237470_prepare.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn prepare_237470(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    prepare_237470_body(&mut m, this)
}

fn prepare_237470_body(m: &mut Mem<'_>, this: u32) {
    let mut level: i32 = 0i32;
    m.w_u16(
        this.wrapping_add(0x704 /* classEM_CONTROLLER::m704 */),
        0u16,
    );
    m.w_u16(
        this.wrapping_add(0x706 /* classEM_CONTROLLER::m706 */),
        0u16,
    );
    m.w_u16(
        this.wrapping_add(0x70a /* classEM_CONTROLLER::m70a */),
        0u16,
    );
    m.w_u8(this.wrapping_add(0x659 /* classEM_CONTROLLER::m659 */), 0u8);
    m.w_u8(this.wrapping_add(0x810 /* classEM_CONTROLLER::m810 */), 0u8);
    m.w_u8(this.wrapping_add(0x811 /* classEM_CONTROLLER::m811 */), 0u8);
    level = 2i32;
    's0: {
        match (m.r_i8(0x55f855u32) as i32) {
            1i32 | 4i32 => {
                if ((({
                    let __t1: i32 = (m.r_i8(0x55f855u32) as i32);
                    prepare_237470__mode_1(m, __t1)
                } != 0)
                    || ({
                        let __t2: i32 = (m.r_i8(0x55f855u32) as i32);
                        prepare_237470__mode_4(m, __t2)
                    } != 0))
                    && (({
                        let __t3: u32 =
                            m.r_u32(this.wrapping_add(0x640 /* classEM_CONTROLLER::mpEm */));
                        (m.call(0x291970, &[rt::sx(__t3)], &[]).0 as u32)
                    } & 1u32)
                        != 0))
                {
                    if (prepare_237470__rank_ok(m) != 0) {
                        m.w_u8(this.wrapping_add(0xba8 /* classEM_CONTROLLER::mBa8 */), 2u8);
                        if (m.r_i8(0x4e7ea1u32) != 0) {
                            m.w_u8(this.wrapping_add(0xba8 /* classEM_CONTROLLER::mBa8 */), 1u8);
                        }
                    } else {
                        m.w_u8(this.wrapping_add(0xba8 /* classEM_CONTROLLER::mBa8 */), 0u8);
                    }
                }
                level = 2i32;
            }
            5i32 | 6i32 => {
                if (({
                    let __t4: i32 = (m.r_i8(0x55f855u32) as i32);
                    prepare_237470__mode_5(m, __t4)
                } != 0)
                    || ({
                        let __t5: i32 = (m.r_i8(0x55f855u32) as i32);
                        prepare_237470__mode_6(m, __t5)
                    } != 0))
                {
                    if (({
                        let __t6: i32 = (m.r_i8(0x55f855u32) as i32);
                        prepare_237470__mode_5b(m, __t6)
                    } != 0)
                        && !({
                            let __t7: u32 = 0x55f830u32;
                            (m.call(0x36c370, &[rt::sx(__t7)], &[]).0 as i32)
                        } != 0))
                    {
                        m.w_u8(this.wrapping_add(0xba8 /* classEM_CONTROLLER::mBa8 */), 0u8);
                    } else {
                        if (({
                            let __t8: u32 =
                                m.r_u32(this.wrapping_add(0x640 /* classEM_CONTROLLER::mpEm */));
                            (m.call(0x291970, &[rt::sx(__t8)], &[]).0 as u32)
                        } & 1u32)
                            != 0)
                        {
                            if (((prepare_237470__rank_ok(m) != 0)
                                && !((m.r_i8(0x4e7e9fu32) as i32) > {
                                    let __t9: u32 = this;
                                    (m.call(0x292730, &[rt::sx(__t9)], &[]).0 as i32)
                                }))
                                || (({
                                    let __a = (m.r_u32(0x4e6e60u32))
                                        .wrapping_add(off!(classWORK_CORE, mCondition2));
                                    m.r_u64(__a)
                                } & 8u64)
                                    != 0))
                            {
                                m.w_u8(
                                    this.wrapping_add(0xba8 /* classEM_CONTROLLER::mBa8 */),
                                    1u8,
                                );
                            } else {
                                m.w_u8(
                                    this.wrapping_add(0xba8 /* classEM_CONTROLLER::mBa8 */),
                                    0u8,
                                );
                            }
                        }
                    }
                }
                level = 1i32;
            }
            _ => {}
        }
    }
    if ((m.r_i8(this.wrapping_add(0xbaa /* classEM_CONTROLLER::mBaa */)) as i32) > 0i32) {
        m.w_u8(
            this.wrapping_add(0xba9 /* classEM_CONTROLLER::mBa9 */),
            (level as u8),
        );
    } else {
        m.w_u8(this.wrapping_add(0xba9 /* classEM_CONTROLLER::mBa9 */), 0u8);
    }
    if !(m.r_i8(this.wrapping_add(0x699 /* classEM_CONTROLLER::m699 */)) != 0) {
        {
            let __t10: u32 = this;
            {
                let _ = m.call(0x235230, &[rt::sx(__t10)], &[]);
            }
        };
        if !({
            let __t11: u32 = this;
            (m.call(0x28ffc0, &[rt::sx(__t11)], &[]).0 as i32)
        } != 0)
        {
            let _ = {
                let __t12: u32 = this;
                (m.call(0x28fe40, &[rt::sx(__t12)], &[]).0 as i32)
            };
        }
        let _ = {
            let __t13: u32 = this;
            (m.call(0x28fd40, &[rt::sx(__t13)], &[]).0 as i32)
        };
    }
    {
        let __a = this.wrapping_add(0x684 /* classEM_CONTROLLER::m684 */);
        let __v = (m.r_u32(this.wrapping_add(0x62c /* classEM_CONTROLLER::m62c */)) as u8);
        m.w_u8(__a, __v);
    }
    if (m.r_u32(this.wrapping_add(0xb54 /* classEM_CONTROLLER::mpB54 */)) != 0) {
        {
            let __a = this.wrapping_add(0x685 /* classEM_CONTROLLER::m685 */);
            let __v = {
                let __a = (m.r_u32(this.wrapping_add(0xb54 /* classEM_CONTROLLER::mpB54 */)))
                    .wrapping_add(0x38 /* OTHER_TASK::m38 */);
                m.r_u8(__a)
            };
            m.w_u8(__a, __v);
        }
    }
}

fn prepare_237470__rank_ok(m: &mut Mem<'_>) -> u8 {
    return (!((m.r_i8(0x4e7e97u32) as i32) < (m.r_i8(0x4e7ea0u32) as i32)) as u8);
}

fn prepare_237470__mode_6(m: &mut Mem<'_>, mut mode: i32) -> u8 {
    return ((mode == 6i32) as u8);
}

fn prepare_237470__mode_5b(m: &mut Mem<'_>, mut mode: i32) -> i32 {
    return ((mode == 5i32) as i32);
}

fn prepare_237470__mode_5(m: &mut Mem<'_>, mut mode: i32) -> u8 {
    return ((mode == 5i32) as u8);
}

fn prepare_237470__mode_4(m: &mut Mem<'_>, mut mode: i32) -> u8 {
    return ((mode == 4i32) as u8);
}

fn prepare_237470__mode_1(m: &mut Mem<'_>, mut mode: i32) -> u8 {
    return ((mode == 1i32) as u8);
}

pub(super) fn run_237470(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        prepare_237470_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classWORK_CORE, mCondition2) == 0x30);
};
