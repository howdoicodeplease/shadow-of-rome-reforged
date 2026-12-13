//! Draft translations of `c_fade_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classFADE_TASK::task_move` at `0x21e390` (696 bytes), from `c_fade_task/21e390_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_21e390(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_21e390_body(&mut m, this)
}

fn task_move_21e390_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x10);
    let mut ot_prio: u32 = 0u32;
    let mut x: i16 = 0i16;
    let mut alpha: u8 = 0u8;
    ot_prio = 5u32;
    if !((m.r_u32(0x4ea170u32) & 0x20000u32) != 0) {
        if ((m.r_u32(this.wrapping_add(off!(classFADE_TASK, mFade_attr))) & 32u32) != 0) {
            {
                let __t1 = this.wrapping_add(off!(classFADE_TASK, mFade_attr));
                {
                    let __a = __t1;
                    let __v = (m.r_u32(__t1) & 0xffffffdfu32);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __t2: u32 = 0x4bd720u32;
                let __t3: u32 = 0x21e950u32;
                {
                    let _ = m.call(0x12e1d0, &[rt::sx(__t2), rt::sx(__t3)], &[]);
                }
            };
        }
        if ((m.r_i16(this.wrapping_add(off!(classFADE_TASK, mFade_timer))) as i32) != 0i32) {
            {
                let __t4 = this.wrapping_add(off!(classFADE_TASK, mFade_timer));
                {
                    let __a = __t4;
                    let __v = ((m.r_i16(__t4) as i32).wrapping_sub(1i32) as i16);
                    m.w_i16(__a, __v);
                }
            }
        } else {
            {
                let __t5 = this.wrapping_add(off!(classFADE_TASK, mFade_attr));
                {
                    let __a = __t5;
                    let __v = (m.r_u32(__t5) | 2u32);
                    m.w_u32(__a, __v);
                }
            }
        }
    }
    if !({
        let __t6: u32 = this;
        task_move_21e390__fade_end_check(m, __t6)
    } != 0)
    {
        if !((m.r_u32(this.wrapping_add(off!(classFADE_TASK, mFade_attr))) & 4u32) != 0) {
            m.w_u8(this /* classFADE_TASK::mRno0 */, 2u8);
            m.w_u8(this.wrapping_add(1 /* classFADE_TASK::mRno1 */), 0u8);
            m.w_u8(this.wrapping_add(2 /* classFADE_TASK::mRno2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classFADE_TASK::mRno3 */), 0u8);
        } else {
            if ((m.r_u32(this.wrapping_add(off!(classFADE_TASK, mFade_attr))) & 0x100000u32) != 0) {
                if ((m.r_u32(this.wrapping_add(off!(classFADE_TASK, mFade_attr))) & 0x40000u32)
                    != 0)
                {
                    {
                        let __t7 = this.wrapping_add(off!(classFADE_TASK, mFade_attr));
                        {
                            let __a = __t7;
                            let __v = (m.r_u32(__t7) & 0xfffbffffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                {
                    let __t8 = this.wrapping_add(0x18 /* classFADE_TASK::mTimer */);
                    {
                        let __a = __t8;
                        let __v = ((m.r_i16(__t8) as i32).wrapping_add(1i32) as i16);
                        m.w_i16(__a, __v);
                    }
                }
                if ((m.r_i16(this.wrapping_add(0x18 /* classFADE_TASK::mTimer */)) as i32) > 1i32) {
                    x = 0x1d8i16;
                    ot_prio = 3u32;
                    let _ = {
                        let __t9: u32 = 0x4f0830u32;
                        let __t10: u32 = (fp + 0);
                        let __t11: u16 = 0x2ecu16;
                        let __t12: u8 = ((if (m
                            .r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mMess_type)))
                            != 0)
                        {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t13: u32 = (((if ((m
                            .r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mLanguage)))
                            as i32)
                            != 1i32)
                        {
                            221i32
                        } else {
                            204i32
                        }) | 0x2000i32) as u32);
                        (m.call(
                            0x218320,
                            &[
                                rt::sx(__t9),
                                rt::sx(__t10),
                                __t11 as u64,
                                __t12 as u64,
                                rt::sx(__t13),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    x = ((x as i32).wrapping_sub(m.r_i32((fp + 0).wrapping_add(8))) as i16);
                    let _ = {
                        let __t14: u32 = 0x4f0830u32;
                        let __t15: u16 = (0x2e9i32.wrapping_add(
                            ((m.r_i16(this.wrapping_add(0x18 /* classFADE_TASK::mTimer */))
                                as i32)
                                .wrapping_shr(5u32)
                                & 3i32),
                        ) as u16);
                        let __t16: u8 = ((if (m
                            .r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mMess_type)))
                            != 0)
                        {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t17: i16 = x;
                        let __t18: i16 = 0x190i16;
                        let __t19: u32 = (((if ((m
                            .r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mLanguage)))
                            as i32)
                            != 1i32)
                        {
                            221i32
                        } else {
                            204i32
                        }) | 0x2e00i32) as u32);
                        let __t20: u32 = 0xfffffeu32;
                        let __t21: u8 = 96u8;
                        (m.call(
                            0x2183d0,
                            &[
                                rt::sx(__t14),
                                __t15 as u64,
                                __t16 as u64,
                                __t17 as i64 as u64,
                                __t18 as i64 as u64,
                                rt::sx(__t19),
                                rt::sx(__t20),
                                __t21 as u64,
                            ],
                            &[],
                        )
                        .0 as i16)
                    };
                }
                m.w_u8(0x4ea14bu32, 0u8);
            }
        }
    }
    if ((m.r_u32(this.wrapping_add(off!(classFADE_TASK, mFade_attr))) & 4u32) != 0) {
        alpha = (128i32.wrapping_sub(rt::div_s32(
            (m.r_i16(this.wrapping_add(off!(classFADE_TASK, mFade_timer))) as i32)
                .wrapping_shl(7u32),
            (m.r_i16(this.wrapping_add(off!(classFADE_TASK, mFade_timer_max))) as i32),
        )) as u8);
    } else {
        alpha = (rt::div_s32(
            (m.r_i16(this.wrapping_add(off!(classFADE_TASK, mFade_timer))) as i32)
                .wrapping_shl(7u32),
            (m.r_i16(this.wrapping_add(off!(classFADE_TASK, mFade_timer_max))) as i32),
        ) as u8);
    }
    {
        let __t22: u32 = this;
        let __t23: u32 =
            (m.r_u32(this.wrapping_add(off!(classFADE_TASK, mFade_rgba))) & 0xffffffu32);
        let __t24: u8 = alpha;
        let __t25: u32 = m.r_u32(this.wrapping_add(off!(classFADE_TASK, mFade_prio)));
        let __t26: u32 = ot_prio;
        let __t27: u8 = m.r_u8(this.wrapping_add(off!(classFADE_TASK, mKind)));
        {
            let _ = m.call(
                0x21e150,
                &[
                    rt::sx(__t22),
                    rt::sx(__t23),
                    __t24 as u64,
                    rt::sx(__t25),
                    rt::sx(__t26),
                    __t27 as u64,
                ],
                &[],
            );
        }
    };
    m.leave(fp);
}

fn task_move_21e390__fade_end_check(m: &mut Mem<'_>, mut p: u32) -> i32 {
    if !({
        let __t1: u32 = 0x4bd720u32;
        let __t2: u32 = 3u32;
        (m.call(0x12e0e0, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
    } != 0)
    {
        return 0i32;
    }
    if !((m.r_u32(p.wrapping_add(off!(classFADE_TASK, mFade_attr))) & 1u32) != 0) {
        return 0i32;
    }
    if ((m.r_u32(p.wrapping_add(off!(classFADE_TASK, mFade_attr))) & 2u32) != 0) {
        return 0i32;
    }
    return 1i32;
}

pub(super) fn run_21e390(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_21e390_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mLanguage) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mMess_type) == 0xf);
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mFade_attr) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mFade_prio) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mFade_rgba) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mFade_timer) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mFade_timer_max) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mKind) == 0x1a);
};

/// `Fade_task_main` at `0x21e950` (440 bytes), from `c_fade_task/21e950_Fade_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn fade_task_main_21e950(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    fade_task_main_21e950_body(&mut m)
}

fn fade_task_main_21e950_body(m: &mut Mem<'_>) {
    m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno0)), 0u8);
    m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno1)), 0u8);
    m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
    m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
    'l0: while true {
        m.step();
        's1: {
            let __entry: usize =
                match (m.r_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno0))) as i32) {
                    0i32 => 0,
                    1i32 => 1,
                    _ => 2,
                };
            if __entry <= 0 {
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno1)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
                m.w_i16(
                    0x503b40u32.wrapping_add(off!(classFADE_TASK, mTimer16)),
                    0i16,
                );
                {
                    let __t1 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mStatus_flg));
                    {
                        let __a = __t1;
                        let __v = (m.r_u32(__t1) | 0x20000000u32);
                        m.w_u32(__a, __v);
                    }
                }
            }
            if __entry <= 1 {
                {
                    let __t2: u32 = 0x503b40u32;
                    {
                        let _ = m.call(0x21e390, &[rt::sx(__t2)], &[]);
                    }
                };
                break 's1;
            }
            if __entry <= 2 {
                if ((m.r_u32(0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr)))
                    & 0x40000u32)
                    != 0)
                {
                    m.w_u8(0x4ea140u32.wrapping_add(off!(classSYSTEM, mBg_type)), 0u8);
                    {
                        let __t3 = 0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr));
                        {
                            let __a = __t3;
                            let __v = (m.r_u32(__t3) & 0xfffbffffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                if ((m.r_u32(0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr)))
                    & 0x80000u32)
                    != 0)
                {
                    {
                        let __t4 = 0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr));
                        {
                            let __a = __t4;
                            let __v = (m.r_u32(__t4) & 0xfff7ffffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __t5 = (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                            .wrapping_add(4);
                        {
                            let __a = __t5;
                            let __v = (m.r_u32(__t5) & 0x9e7fffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __a = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set));
                        let __v = (((m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(4),
                        ) | m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(8),
                        )) | m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(0xc),
                        )) | m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(0x10),
                        ));
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u32(
                    0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr)),
                    0u32,
                );
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno0)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno1)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
                {
                    let __t6 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mStatus_flg));
                    {
                        let __a = __t6;
                        let __v = (m.r_u32(__t6) & 0xdfffffffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t7: u32 = 0x4bd720u32;
                    {
                        let _ = m.call(0x12e180, &[rt::sx(__t7)], &[]);
                    }
                };
                break 's1;
            }
        }
        {
            let __t8: u32 = 0x4bd720u32;
            let __t9: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t8), __t9 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_21e950(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        fade_task_main_21e950_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mFade_attr) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classFADE_TASK, mTimer16) == 0x18);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mBg_type) == 0xb);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mStatus_flg) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mStop_set) == 0x44);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno3) == 0x3);
};

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `fade_task_main_21e950_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_21e950_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_21e950_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_21e950_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            let __entry: usize =
                match (m.r_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno0))) as i32) {
                    0i32 => 0,
                    1i32 => 1,
                    _ => 2,
                };
            if __entry <= 0 {
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno1)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
                m.w_i16(
                    0x503b40u32.wrapping_add(off!(classFADE_TASK, mTimer16)),
                    0i16,
                );
                {
                    let __t1 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mStatus_flg));
                    {
                        let __a = __t1;
                        let __v = (m.r_u32(__t1) | 0x20000000u32);
                        m.w_u32(__a, __v);
                    }
                }
            }
            if __entry <= 1 {
                {
                    let __t2: u32 = 0x503b40u32;
                    {
                        let _ = m.call(0x21e390, &[rt::sx(__t2)], &[]);
                    }
                };
                break 's1;
            }
            if __entry <= 2 {
                if ((m.r_u32(0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr)))
                    & 0x40000u32)
                    != 0)
                {
                    m.w_u8(0x4ea140u32.wrapping_add(off!(classSYSTEM, mBg_type)), 0u8);
                    {
                        let __t3 = 0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr));
                        {
                            let __a = __t3;
                            let __v = (m.r_u32(__t3) & 0xfffbffffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                if ((m.r_u32(0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr)))
                    & 0x80000u32)
                    != 0)
                {
                    {
                        let __t4 = 0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr));
                        {
                            let __a = __t4;
                            let __v = (m.r_u32(__t4) & 0xfff7ffffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __t5 = (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                            .wrapping_add(4);
                        {
                            let __a = __t5;
                            let __v = (m.r_u32(__t5) & 0x9e7fffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __a = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set));
                        let __v = (((m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(4),
                        ) | m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(8),
                        )) | m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(0xc),
                        )) | m.r_u32(
                            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                                .wrapping_add(0x10),
                        ));
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u32(
                    0x503b40u32.wrapping_add(off!(classFADE_TASK, mFade_attr)),
                    0u32,
                );
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno0)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno1)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
                m.w_u8(0x503b40u32.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
                {
                    let __t6 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mStatus_flg));
                    {
                        let __a = __t6;
                        let __v = (m.r_u32(__t6) & 0xdfffffffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t7: u32 = 0x4bd720u32;
                    {
                        let _ = m.call(0x12e180, &[rt::sx(__t7)], &[]);
                    }
                };
                break 's1;
            }
        }
{
            let __t8: u32 = 0x4bd720u32;
            let __t9: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t8), __t9 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
