//! Enemy, object and control-code routines that had no port: three keep constant tables as
//! function-local `static` data (which the translator cannot place), and
//! three copy a function table onto the stack and call through it.
//!
//! * `em30_last_func` (0x392fe0), `em31_special_terrace_jump` (0x3a6cb0) and
//!   `om10_init` (0x2f12a0): translated by `tools/decomp2rs` from a copy of
//!   the decomp in which the statics name their retail addresses, found in
//!   the ELF's data by value and confirmed at each function's load:
//!   em30 `offvec` 0x47e930, `uvec` 0x47e940; em31 `terrace_point_tbl`
//!   0x483410; om10 `rad1` 0x466240, `rad0` 0x466250.
//! * `em2e_move00` (0x375fb0), `em43_move_attack` (0x3683b0) and
//!   `emfa_move0_normal` (0x408e30): hand-written from the retail code. Each
//!   copies a constant table (0x473370, 12 entries; 0x472fe0, 5; 0x4957a0, 5)
//!   to its frame and calls the entry the state byte picks; reading the
//!   table in place gives the same handler for every in-range state.
//!
//! * `classEM_CTRLCODE::reg_value_size_test` (0x22dfd0): translated by
//!   `tools/decomp2rs` once it chose between the `long` and `float`
//!   overloads of the compare helpers (0x22e140 / 0x22e2a0) by argument
//!   type.
//!
//! All seven are checked with `tools/port-check` against the original.

#![allow(unused_labels, unused_assignments, dead_code, unused_mut, unused_variables, unused_parens, unused_braces, non_snake_case, clippy::all)]

use crate::gen::GenPort;
use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// A 32-bit register value as the EE holds it (sign-extended).
fn sx(v: u32) -> u64 {
    v as i32 as i64 as u64
}

/// Verified ports.
pub const PORTS: &[GenPort] = &[
    GenPort { addr: 0x22dfd0, name: "reg_value_size_test__16classEM_CTRLCODEFiii", run: run_22dfd0 },
    GenPort { addr: 0x2f12a0, name: "om10_init__FP7classOM", run: run_2f12a0 },
    GenPort { addr: 0x3683b0, name: "em43_move_attack__FP12classEMNPC_EX", run: run_3683b0 },
    GenPort { addr: 0x375fb0, name: "em2e_move00__FP12classEMNPC_EX", run: run_375fb0 },
    GenPort { addr: 0x392fe0, name: "em30_last_func__FP15classEMNPC_CORE", run: run_392fe0 },
    GenPort { addr: 0x3a6cb0, name: "em31_special_terrace_jump__FP15classEMNPC_CORE", run: run_3a6cb0 },
    GenPort { addr: 0x408e30, name: "emfa_move0_normal__FP12classEMNPC_EX", run: run_408e30 },
];

/// `em2e_move00` (0x375fb0): calls entry `this[0x16]` of the 12-entry table
/// at 0x473370 with the enemy.
fn run_375fb0(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = rt_arg(int, 0) as u32;
    let idx = g.read_u8(a0.wrapping_add(0x16)) as u32;
    let h = g.read_u32(0x473370u32.wrapping_add(idx << 2));
    g.call(h, &[sx(a0)], &[]);
    (0, Ps2F32::ZERO)
}

/// `em43_move_attack` (0x3683b0): calls entry `this[0x738] - 5` of the
/// 5-entry table at 0x472fe0; a non-zero result sets byte 0x9e5.
fn run_3683b0(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = rt_arg(int, 0) as u32;
    let idx = (g.read_u8(a0.wrapping_add(0x738)) as u32).wrapping_sub(5);
    let h = g.read_u32(0x472fe0u32.wrapping_add(idx << 2));
    let (r, _) = g.call(h, &[sx(a0)], &[]);
    if r != 0 {
        g.write_u8(a0.wrapping_add(0x9a0 + 0x45), 1);
    }
    (0, Ps2F32::ZERO)
}

/// `emfa_move0_normal` (0x408e30): calls entry `this[0x738]` of the 5-entry
/// table at 0x4957a0; a non-zero low byte of the result sets byte 0x9b6.
fn run_408e30(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = rt_arg(int, 0) as u32;
    let idx = g.read_u8(a0.wrapping_add(0x738)) as u32;
    let h = g.read_u32(0x4957a0u32.wrapping_add(idx << 2));
    let (r, _) = g.call(h, &[sx(a0)], &[]);
    if r & 0xff != 0 {
        g.write_u8(a0.wrapping_add(0x9a0 + 0x16), 1);
    }
    (0, Ps2F32::ZERO)
}


/// `em30_last_func` at `0x392fe0` (368 bytes), from `em30/392fe0_em30_last_func.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn em30_last_func_392fe0(g: &mut dyn Guest, pEm: u32) {
    let mut m = Mem::new(g);
    em30_last_func_392fe0_body(&mut m, pEm)
}

fn em30_last_func_392fe0_body(m: &mut Mem<'_>, mut pEm: u32) {
    let fp = m.enter(0x50);
    let mut dir: i16 = 0i16;
    let mut pPl: u32 = 0u32;
    pPl = {
        let __t1: u32 = 0x4e69e0u32;
        let __t2: i32 = 0i32;
        let __t3: u32 = 0x0u32;
        (m.call(0x16e300, &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)], &[]).0 as u32)
    };
    if ((({ let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0xa /* EM30_STATE::mRide */); m.r_u8(__a) } as i32) != 0i32) && (({ let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0x18 /* EM30_STATE::mpObj */); m.r_u32(__a) } as u32) != 0u32)) {
        {
            let __t4: u32 = (fp + 0);
            let __t5: u32 = ({ let __a = ({ let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0x18 /* EM30_STATE::mpObj */); m.r_u32(__a) }).wrapping_add(0xe0 /* classOBJ::me0 */); m.r_u32(__a) }).wrapping_add(0x200);
            let __t6: u32 = 0x47e940u32;
            {
            let _ = m.call(0x103000, &[rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[]);
        }
        };
        dir = {
            let __t7: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
            let __t8: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
            let __t9: Ps2F32 = m.r_f32((fp + 0));
            let __t10: Ps2F32 = m.r_f32((fp + 0).wrapping_add(8));
            (m.call(0x132190, &[], &[__t7, __t8, __t9, __t10]).0 as i16)
        };
        {
            let __t11: u32 = (fp + 0x10);
            let __t12: i16 = ((({ let __a = pEm.wrapping_add(0xb2 /* classEMNPC_CORE::mDir_y */); m.r_i16(__a) } as i32).wrapping_sub((dir as i32)) & 0xfffi32) as i16);
            {
            let _ = m.call(0x133230, &[rt::sx(__t11), __t12 as i64 as u64], &[]);
        }
        };
        {
            let __t13: u32 = (fp + 0x10).wrapping_add(0x30);
            let __t14: u32 = 0x47e930u32;
            em30_last_func_392fe0__scevu0copyvector(m, __t13, __t14)
        };
        {
            let __t15: u32 = pEm.wrapping_add(0x60 /* classEMNPC_CORE::mMat */);
            let __t16: u32 = ({ let __a = ({ let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0x18 /* EM30_STATE::mpObj */); m.r_u32(__a) }).wrapping_add(0xe0 /* classOBJ::me0 */); m.r_u32(__a) }).wrapping_add(0x200);
            let __t17: u32 = (fp + 0x10);
            {
            let _ = m.call(0x103030, &[rt::sx(__t15), rt::sx(__t16), rt::sx(__t17)], &[]);
        }
        };
        {
            let __t18: u32 = pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */);
            let __t19: u32 = pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */);
            let __t20: u32 = ({ let __a = ({ let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0x18 /* EM30_STATE::mpObj */); m.r_u32(__a) }).wrapping_add(0xe0 /* classOBJ::me0 */); m.r_u32(__a) }).wrapping_add(0x230);
            {
            let _ = m.call(0x103220, &[rt::sx(__t18), rt::sx(__t19), rt::sx(__t20)], &[]);
        }
        };
        if (({ let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0x1e /* EM30_STATE::mRide_timer */); m.r_i16(__a) } as i32) != 0i32) {
            {
                let __t21 = (m.r_u32(0x4b1f14u32)).wrapping_add(0x1e /* EM30_STATE::mRide_timer */);
                {
                    let __a = __t21;
                    let __v = ((m.r_i16(__t21) as i32).wrapping_sub(1i32) as i16);
                    m.w_i16(__a, __v);
                }
            }
        }
    } else {
        if (({ let __a = pEm.wrapping_add(0x15 /* classEMNPC_CORE::m15 */); m.r_u8(__a) } as i32) == 1i32) {
            {
                let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0x1d /* EM30_STATE::mCall */);
                let __v = 0u8;
                m.w_u8(__a, __v);
            }
        }
        if (((m.r_u64(pPl.wrapping_add(0x20 /* classPLAYER::mCondition */)) & 0x80000000u64) != 0) && !((m.r_u64(pPl.wrapping_add(0x20 /* classPLAYER::mCondition */)) & 0x200000000u64) != 0)) {
            {
                let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0xb /* EM30_STATE::mAlert */);
                let __v = 20u8;
                m.w_u8(__a, __v);
            }
        } else {
            if (({ let __a = (m.r_u32(0x4b1f14u32)).wrapping_add(0xb /* EM30_STATE::mAlert */); m.r_u8(__a) } as i32) != 0i32) {
                {
                    let __t22 = (m.r_u32(0x4b1f14u32)).wrapping_add(0xb /* EM30_STATE::mAlert */);
                    {
                        let __a = __t22;
                        let __v = ((m.r_u8(__t22) as i32).wrapping_sub(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
        }
    }
    m.leave(fp);
}

/// `sceVu0CopyVector`: retail inline assembly, ported in `vu0lib`.
fn em30_last_func_392fe0__scevu0copyvector(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

fn run_392fe0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        em30_last_func_392fe0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}


/// `em31_special_terrace_jump` at `0x3a6cb0` (976 bytes), from `em31/3a6cb0_em31_special_terrace_jump.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - classMOTION_SPLINE has virtual functions: layout includes a vtable pointer
/// - unsigned int to float conversion (sequence unverified)
/// - virtual calls dispatch through the object's vtable
pub fn em31_special_terrace_jump_3a6cb0(g: &mut dyn Guest, pEm: u32) {
    let mut m = Mem::new(g);
    em31_special_terrace_jump_3a6cb0_body(&mut m, pEm)
}

fn em31_special_terrace_jump_3a6cb0_body(m: &mut Mem<'_>, mut pEm: u32) {
    let fp = m.enter(0x20);
    let mut pTp: u32 = 0u32;
    let mut dist: Ps2F32 = Ps2F32::ZERO;
    let mut frame: u32 = 0u32;
    let mut d: Ps2F32 = Ps2F32::ZERO;
    pTp = 0x483410u32.wrapping_add(({ let __a = ({ let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(0x20 /* GAME_STATE::m20 */); m.r_u32(__a) }).wrapping_add(2 /* TERRACE::m2 */); m.r_u8(__a) } as u32).wrapping_mul(8));
    's0: {
        let __entry: usize = match ({ let __a = pEm.wrapping_add(0x73b /* classEMNPC_CORE::m73b */); m.r_u8(__a) } as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            _ => 4,
        };
        if __entry <= 0 {
            {
                let __t1 = pEm.wrapping_add(0x73b /* classEMNPC_CORE::m73b */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            {
                let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(8 /* GAME_STATE::m8 */);
                let __v = 1u8;
                m.w_u8(__a, __v);
            }
            {
                let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(0x45 /* GAME_STATE::m45 */);
                let __v = 1u8;
                m.w_u8(__a, __v);
            }
            {
                let __t2: u32 = pEm;
                let __t3: i32 = 0i32;
                let __t4: i32 = 0i32;
                {
                let _ = m.call(0x1b6e60, &[rt::sx(__t2), __t3 as i64 as u64, __t4 as i64 as u64], &[]);
            }
            };
            {
                let __t5: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                let __t6: i32 = 0xac2i32;
                let __t7: i32 = 64i32;
                let __t8: u32 = { let __vt = m.r_u32(__t5.wrapping_add(0x0)); m.r_u32(__vt.wrapping_add(0x10)) };
                {
                let _ = m.call(__t8, &[rt::sx(__t5), __t6 as i64 as u64, __t7 as i64 as u64], &[]);
            }
            };
        }
        if __entry <= 1 {
            {
                let __t9 = ({ let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) }).wrapping_add(0x34 /* classMOTION_SPLINE::m34 */);
                {
                    let __a = __t9;
                    let __v = (m.r_i32(__t9) | 8i32);
                    m.w_i32(__a, __v);
                }
            }
            {
                let __t10: u32 = pEm.wrapping_add(0xb2 /* classEMNPC_CORE::mB2 */);
                let __t11: i16 = { let __a = ({ let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(0x20 /* GAME_STATE::m20 */); m.r_u32(__a) }).wrapping_add(6 /* TERRACE::m6 */); m.r_i16(__a) };
                let __t12: i16 = 128i16;
                {
                let _ = m.call(0x131f20, &[rt::sx(__t10), __t11 as i64 as u64, __t12 as i64 as u64], &[]);
            }
            };
            if (({
                let __t13: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                let __t14: u32 = 0u32;
                (m.call(0x23e470, &[rt::sx(__t13), rt::sx(__t14)], &[]).0 as u32)
            } & 0x20000u32) != 0) {
                {
                    let __t15 = pEm.wrapping_add(0x73b /* classEMNPC_CORE::m73b */);
                    {
                        let __a = __t15;
                        let __v = ((m.r_u8(__t15) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __t16 = pEm.wrapping_add(0x730 /* classEMNPC_CORE::m730 */);
                    {
                        let __a = __t16;
                        let __v = (((m.r_i8(__t16) as i32) | 7i32) as i8);
                        m.w_i8(__a, __v);
                    }
                }
                {
                    let __a = pEm.wrapping_add(0x4cd /* classEMNPC_CORE::mMuteki_flag */);
                    let __v = (-1i8);
                    m.w_i8(__a, __v);
                }
                {
                    let __a = pEm.wrapping_add(0x4c8 /* classEMNPC_CORE::mJump_flag */);
                    let __v = 1i8;
                    m.w_i8(__a, __v);
                }
                {
                    let __t17: u32 = 0x242f0600u32;
                    let __t18: u32 = (pEm as u32);
                    let __t19: u8 = 2u8;
                    let __t20: u8 = { let __a = pEm.wrapping_add(2 /* classEMNPC_CORE::mId */); m.r_u8(__a) };
                    let __t21: u32 = pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */);
                    let __t22: u32 = 0u32;
                    let __t23: i8 = 0i8;
                    let __t24: u8 = 0u8;
                    {
                    let _ = m.call(0x22ae70, &[rt::sx(__t17), rt::sx(__t18), __t19 as u64, __t20 as u64, rt::sx(__t21), rt::sx(__t22), __t23 as i64 as u64, __t24 as u64], &[]);
                }
                };
                's1: {
                    match (m.r_f32(pTp).to_i32() as i32) {
                        0i32 => {
                            dist = (m.r_f32(pTp.wrapping_add(4)) - { let __a = pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */); m.r_f32(__a) });
                            frame = ({
                                let __t25: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                                let __t26: u32 = 0u32;
                                (m.call(0x23e4d0, &[rt::sx(__t25), rt::sx(__t26)], &[]).0 as u32)
                            }).wrapping_sub(16u32);
                            frame = frame.wrapping_sub({
                                let __t27: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                                let __t28: u32 = 0u32;
                                (m.call(0x23e530, &[rt::sx(__t27), rt::sx(__t28)], &[]).0 as u32)
                            });
                            {
                                let __a = pEm.wrapping_add(0x240 /* classEMNPC_CORE::mSpd_x */);
                                let __v = (dist / rt::f32_from_u32(frame));
                                m.w_f32(__a, __v);
                            }
                            {
                                let __a = pEm.wrapping_add(0x248 /* classEMNPC_CORE::mSpd_z */);
                                let __v = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                m.w_f32(__a, __v);
                            }
                        }
                        2i32 => {
                            dist = (m.r_f32(pTp.wrapping_add(4)) - { let __a = (pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */)).wrapping_add(8); m.r_f32(__a) });
                            frame = ({
                                let __t29: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                                let __t30: u32 = 0u32;
                                (m.call(0x23e4d0, &[rt::sx(__t29), rt::sx(__t30)], &[]).0 as u32)
                            }).wrapping_sub(16u32);
                            frame = frame.wrapping_sub({
                                let __t31: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                                let __t32: u32 = 0u32;
                                (m.call(0x23e530, &[rt::sx(__t31), rt::sx(__t32)], &[]).0 as u32)
                            });
                            {
                                let __a = pEm.wrapping_add(0x240 /* classEMNPC_CORE::mSpd_x */);
                                let __v = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                m.w_f32(__a, __v);
                            }
                            {
                                let __a = pEm.wrapping_add(0x248 /* classEMNPC_CORE::mSpd_z */);
                                let __v = (dist / rt::f32_from_u32(frame));
                                m.w_f32(__a, __v);
                            }
                        }
                        _ => {}
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            {
                let __t33 = pEm.wrapping_add(0x730 /* classEMNPC_CORE::m730 */);
                {
                    let __a = __t33;
                    let __v = (((m.r_i8(__t33) as i32) | 7i32) as i8);
                    m.w_i8(__a, __v);
                }
            }
            {
                let __t34 = ({ let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) }).wrapping_add(0x34 /* classMOTION_SPLINE::m34 */);
                {
                    let __a = __t34;
                    let __v = (m.r_i32(__t34) | 8i32);
                    m.w_i32(__a, __v);
                }
            }
            {
                let __t35 = pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */);
                {
                    let __a = __t35;
                    let __v = (m.r_f32(__t35) + { let __a = pEm.wrapping_add(0x240 /* classEMNPC_CORE::mSpd_x */); m.r_f32(__a) });
                    m.w_f32(__a, __v);
                }
            }
            {
                let __t36 = (pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */)).wrapping_add(8);
                {
                    let __a = __t36;
                    let __v = (m.r_f32(__t36) + { let __a = pEm.wrapping_add(0x248 /* classEMNPC_CORE::mSpd_z */); m.r_f32(__a) });
                    m.w_f32(__a, __v);
                }
            }
            {
                let __t37: u32 = pEm.wrapping_add(0xb2 /* classEMNPC_CORE::mB2 */);
                let __t38: i16 = { let __a = ({ let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(0x20 /* GAME_STATE::m20 */); m.r_u32(__a) }).wrapping_add(6 /* TERRACE::m6 */); m.r_i16(__a) };
                let __t39: i16 = 128i16;
                {
                let _ = m.call(0x131f20, &[rt::sx(__t37), __t38 as i64 as u64, __t39 as i64 as u64], &[]);
            }
            };
            if (({ let __a = pEm.wrapping_add(0x4c8 /* classEMNPC_CORE::mJump_flag */); m.r_i8(__a) } != 0) && ({
                let __t40: u32 = 0x4c8a60u32;
                let __t41: u32 = pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */);
                let __t42: u32 = (fp + 0);
                let __t43: u32 = (fp + 0x10);
                (m.call(0x1539e0, &[rt::sx(__t40), rt::sx(__t41), rt::sx(__t42), rt::sx(__t43)], &[]).0 as i32)
            } != 0)) {
                d = ({ let __a = (pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */)).wrapping_add(4); m.r_f32(__a) } - m.r_f32((fp + 0).wrapping_add(4)));
                if (if d.ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */) { (-d) } else { d }).ps2_lt(Ps2F32::from_bits(0x40a00000) /* 5.0 */) {
                    {
                        let __t44 = pEm.wrapping_add(0x73b /* classEMNPC_CORE::m73b */);
                        {
                            let __a = __t44;
                            let __v = ((m.r_u8(__t44) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let __a = pEm.wrapping_add(0x4c8 /* classEMNPC_CORE::mJump_flag */);
                        let __v = 0i8;
                        m.w_i8(__a, __v);
                    }
                    {
                        let __t45 = pEm.wrapping_add(0x730 /* classEMNPC_CORE::m730 */);
                        {
                            let __a = __t45;
                            let __v = (((m.r_i8(__t45) as i32) & (-3i32)) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t46: u32 = pEm.wrapping_add(0x90 /* classEMNPC_CORE::mPos */);
                        let __t47: u32 = (fp + 0);
                        em31_special_terrace_jump_3a6cb0__scevu0copyvector(m, __t46, __t47)
                    };
                }
            }
        }
        if __entry <= 3 {
            if ({
                let __t48: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                let __t49: i32 = 0i32;
                let __t50: u32 = { let __vt = m.r_u32(__t48.wrapping_add(0x0)); m.r_u32(__vt.wrapping_add(0xc)) };
                (m.call(__t50, &[rt::sx(__t48), __t49 as i64 as u64], &[]).0 as i32)
            } != 0i32) {
                {
                    let __t51 = pEm.wrapping_add(0x73b /* classEMNPC_CORE::m73b */);
                    {
                        let __a = __t51;
                        let __v = ((m.r_u8(__t51) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __a = pEm.wrapping_add(0x4c8 /* classEMNPC_CORE::mJump_flag */);
                    let __v = 0i8;
                    m.w_i8(__a, __v);
                }
                {
                    let __a = pEm.wrapping_add(0x750 /* classEMNPC_CORE::mNeck_adj_flag */);
                    let __v = 3i16;
                    m.w_i16(__a, __v);
                }
                {
                    let __t52: u32 = pEm;
                    let __t53: i32 = (-1i32);
                    {
                    let _ = m.call(0x248af0, &[rt::sx(__t52), __t53 as i64 as u64], &[]);
                }
                };
                {
                    let __t54: u32 = { let __a = pEm.wrapping_add(0x21c /* classEMNPC_CORE::mpMotion */); m.r_u32(__a) };
                    let __t55: i32 = 0xa30i32;
                    let __t56: i32 = 64i32;
                    let __t57: u32 = { let __vt = m.r_u32(__t54.wrapping_add(0x0)); m.r_u32(__vt.wrapping_add(0x10)) };
                    {
                    let _ = m.call(__t57, &[rt::sx(__t54), __t55 as i64 as u64, __t56 as i64 as u64], &[]);
                }
                };
                {
                    let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(8 /* GAME_STATE::m8 */);
                    let __v = 0u8;
                    m.w_u8(__a, __v);
                }
                {
                    let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(0xd /* GAME_STATE::m13 */);
                    let __v = 0u8;
                    m.w_u8(__a, __v);
                }
                {
                    let __a = (m.r_u32(0x4b1f4cu32)).wrapping_add(0xc /* GAME_STATE::m12 */);
                    let __v = 0u8;
                    m.w_u8(__a, __v);
                }
            }
            break 's0;
        }
    }
    m.leave(fp);
}

/// `sceVu0CopyVector`: retail inline assembly, ported in `vu0lib`.
fn em31_special_terrace_jump_3a6cb0__scevu0copyvector(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

fn run_3a6cb0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        em31_special_terrace_jump_3a6cb0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}


/// `om10_init` at `0x2f12a0` (536 bytes), from `om10/2f12a0_om10_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om10_init_2f12a0(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    om10_init_2f12a0_body(&mut m, pOm)
}

fn om10_init_2f12a0_body(m: &mut Mem<'_>, mut pOm: u32) {
    let fp = m.enter(0x40);
    let mut pOf: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    pOf = pOm.wrapping_add(0x780 /* classOM::mOm_free */);
    pMod = pOm.wrapping_add(0x50 /* classOM::mModel */);
    {
        let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x270 /* classOM::mTimer0 */);
        let __v = 0i16;
        m.w_i16(__a, __v);
    }
    if (({ let __a = pOm.wrapping_add(0x76c /* classOM::mpFree */); m.r_u32(__a) } as u32) == 0u32) {
        {
            let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
            let __v = 2u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        return;
    }
    {
        for __i in 0..16u32 {
            m.w_u8((fp + 0) + __i, 0);
        }
        m.w_f32(((fp + 0) + 0), Ps2F32::from_bits(0xc37a0000) /* -250.0 */);
        m.w_f32(((fp + 0) + 4), Ps2F32::from_bits(0xc2c80000) /* -100.0 */);
        m.w_f32(((fp + 0) + 8), Ps2F32::from_bits(0xc1c80000) /* -25.0 */);
        m.w_f32(((fp + 0) + 0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
        for __i in 0..16u32 {
            m.w_u8((fp + 0x10) + __i, 0);
        }
        m.w_f32(((fp + 0x10) + 0), Ps2F32::from_bits(0x437a0000) /* 250.0 */);
        m.w_f32(((fp + 0x10) + 4), Ps2F32::from_bits(0x42480000) /* 50.0 */);
        m.w_f32(((fp + 0x10) + 8), Ps2F32::from_bits(0x41c80000) /* 25.0 */);
        m.w_f32(((fp + 0x10) + 0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
        let _ = {
            let __t1: u32 = 0x4c8a60u32;
            let __t2: u32 = pOm;
            let __t3: u32 = { let __a = pOm.wrapping_add(0x76c /* classOM::mpFree */); m.r_u32(__a) };
            let __t4: u32 = pOm.wrapping_add(0x90);
            let __t5: i32 = ({ let __a = pOm.wrapping_add(0xb2); m.r_i16(__a) } as i32);
            let __t6: u32 = (fp + 0);
            let __t7: u32 = (fp + 0x10);
            let __t8: i32 = 0i32;
            let __t9: i32 = 16i32;
            (m.call(0x1458b0, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6), rt::sx(__t7), __t8 as i64 as u64, __t9 as i64 as u64], &[]).0 as u32)
        };
    }
    {
        let __a = pOm.wrapping_add(0x1b /* classOM::mFree3 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOf /* OM10_FREE::mpBuf */;
        let __v = {
        let __t10: u32 = 0x4bd6c0u32;
        let __t11: u32 = ((m.r_u16(pMod.wrapping_add(0x6a /* classMODEL::mParts_num */)) as i32).wrapping_shl(7u32) as u32);
        let __t12: i32 = 16i32;
        (m.call(0x12c6c0, &[rt::sx(__t10), rt::sx(__t11), __t12 as i64 as u64], &[]).0 as u32)
    };
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(pOf /* OM10_FREE::mpBuf */) as u32) == 0u32) {
        {
            let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
            let __v = 2u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        m.leave(fp);
        return;
    }
    let _ = {
        let __t13: u32 = pMod;
        let __t14: u32 = m.r_u32(pOf /* OM10_FREE::mpBuf */);
        let __t15: u32 = 1u32;
        let __t16: u32 = ((m.r_u16(pMod.wrapping_add(0x6a /* classMODEL::mParts_num */)) as i32).wrapping_sub(1i32) as u32);
        let __t17: i16 = 0i16;
        let __t18: i16 = 0xfffi16;
        let __t19: Ps2F32 = Ps2F32::from_bits(0x41100000) /* 9.0 */;
        let __t20: Ps2F32 = Ps2F32::from_bits(0xbfc00000) /* -1.5 */;
        let __t21: u32 = 0x14400fbu32;
        (m.call(0x1d8df0, &[rt::sx(__t13), rt::sx(__t14), rt::sx(__t15), rt::sx(__t16), __t17 as i64 as u64, __t18 as i64 as u64, rt::sx(__t21)], &[__t19, __t20]).0 as i32)
    };
    let _ = {
        let __t22: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t23: u32 = pOm;
        let __t24: i32 = 1i32;
        (m.call(0x173550, &[rt::sx(__t22), rt::sx(__t23), __t24 as i64 as u64], &[]).0 as u32)
    };
    {
        let _ = {
            let __t25: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t26: i32 = 0i32;
            let __t27: i32 = 5i32;
            let __t28: i32 = (pOm as i32);
            let __t29: u32 = m.r_u32(pMod.wrapping_add(0x90 /* classMODEL::mpMat */));
            let __t30: u32 = 0x466240u32;
            let __t31: u32 = 0x466250u32;
            let __t32: Ps2F32 = Ps2F32::from_bits(0x42480000) /* 50.0 */;
            let __t33: Ps2F32 = Ps2F32::from_bits(0x42480000) /* 50.0 */;
            let __t34: i32 = 3i32;
            let __t35: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
            (m.call(0x173490, &[rt::sx(__t25), __t26 as i64 as u64, __t27 as i64 as u64, __t28 as i64 as u64, rt::sx(__t29), rt::sx(__t30), rt::sx(__t31), __t34 as i64 as u64], &[__t32, __t33, __t35]).0 as u32)
        };
    }
    {
        let __a = ({
        let __t36: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t37: i32 = 0i32;
        (m.call(0x173230, &[rt::sx(__t36), __t37 as i64 as u64], &[]).0 as u32)
    }).wrapping_add(0x70 /* HIT_WORK::mAttr */);
        let __v = 0xa20000000000000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(4 /* classOM::m4 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    let _ = {
        let __t38: u32 = pMod;
        let __t39: u32 = pOm;
        (m.call(0x14df40, &[rt::sx(__t38), rt::sx(__t39)], &[]).0 as i32)
    };
    {
        for __i in 0..16u32 {
            m.w_u8((fp + 0x20) + __i, 0);
        }
        m.w_f32(((fp + 0x20) + 0), Ps2F32::from_bits(0x437a0000) /* 250.0 */);
        m.w_f32(((fp + 0x20) + 4), Ps2F32::from_bits(0x42c80000) /* 100.0 */);
        m.w_f32(((fp + 0x20) + 8), Ps2F32::from_bits(0x42140000) /* 37.0 */);
        m.w_f32(((fp + 0x20) + 0xc), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        for __i in 0..16u32 {
            m.w_u8((fp + 0x30) + __i, 0);
        }
        m.w_f32(((fp + 0x30) + 0), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        m.w_f32(((fp + 0x30) + 4), Ps2F32::from_bits(0xc2480000) /* -50.0 */);
        m.w_f32(((fp + 0x30) + 8), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        m.w_f32(((fp + 0x30) + 0xc), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        {
            let __t40: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj_obj */);
            let __t41: u32 = pOm;
            let __t42: i32 = 1i32;
            let __t43: u32 = 0x1062u32;
            {
            let _ = m.call(0x1720d0, &[rt::sx(__t40), rt::sx(__t41), __t42 as i64 as u64, rt::sx(__t43)], &[]);
        }
        };
        {
            let __t44: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj_obj */);
            let __t45: u32 = (fp + 0x20);
            let __t46: u32 = 0x0u32;
            let __t47: u32 = (fp + 0x30);
            {
            let _ = m.call(0x171ef0, &[rt::sx(__t44), rt::sx(__t45), rt::sx(__t46), rt::sx(__t47)], &[]);
        }
        };
    }
    {
        let __a = pOm.wrapping_add(0x304 /* classOM::mWeight */);
        let __v = 100i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x380 /* classOM::mLife_max */);
        let __v = 3i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x382 /* classOM::mLife */);
        let __v = 3i16;
        m.w_i16(__a, __v);
    }
    m.leave(fp);
}

fn run_2f12a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om10_init_2f12a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classEM_CTRLCODE::reg_value_size_test` at `0x22dfd0` (360 bytes), from `c_em_ctrlcode/22dfd0_reg_value_size_test.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn reg_value_size_test_22dfd0(g: &mut dyn Guest, this: u32, r0: i32, r1: i32, term: i32) -> i32 {
    let mut m = Mem::new(g);
    reg_value_size_test_22dfd0_body(&mut m, this, r0, r1, term)
}

fn reg_value_size_test_22dfd0_body(m: &mut Mem<'_>, this: u32, mut r0: i32, mut r1: i32, mut term: i32) -> i32 {
    let fp = m.enter(0x18);
    's0: {
        match {
            let __t1: u32 = this;
            let __t2: u32 = (fp + 0);
            let __t3: u32 = (fp + 0x10);
            let __t4: i32 = r0;
            (m.call(0x22e710, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), __t4 as i64 as u64], &[]).0 as i32)
        } {
            1i32 => {
                's1: {
                    match {
                        let __t5: u32 = this;
                        let __t6: u32 = (fp + 8);
                        let __t7: u32 = (fp + 0x14);
                        let __t8: i32 = r1;
                        (m.call(0x22e710, &[rt::sx(__t5), rt::sx(__t6), rt::sx(__t7), __t8 as i64 as u64], &[]).0 as i32)
                    } {
                        1i32 => {
                            {
                                let __r = {
                                let __t9: u32 = this;
                                let __t10: i64 = m.r_i64((fp + 0));
                                let __t11: i64 = m.r_i64((fp + 8));
                                let __t12: i32 = term;
                                (m.call(0x22e140, &[rt::sx(__t9), __t10 as u64, __t11 as u64, __t12 as i64 as u64], &[]).0 as i32)
                            };
                                m.leave(fp);
                                return __r;
                            }
                        }
                        2i32 => {
                            {
                                let __r = {
                                let __t13: u32 = this;
                                let __t14: i64 = m.r_i64((fp + 0));
                                let __t15: i64 = ((m.r_f32((fp + 0x14)).to_i32() as i32) as i64);
                                let __t16: i32 = term;
                                (m.call(0x22e140, &[rt::sx(__t13), __t14 as u64, __t15 as u64, __t16 as i64 as u64], &[]).0 as i32)
                            };
                                m.leave(fp);
                                return __r;
                            }
                        }
                        _ => {}
                    }
                }
            }
            2i32 => {
                's1: {
                    match {
                        let __t17: u32 = this;
                        let __t18: u32 = (fp + 8);
                        let __t19: u32 = (fp + 0x14);
                        let __t20: i32 = r1;
                        (m.call(0x22e710, &[rt::sx(__t17), rt::sx(__t18), rt::sx(__t19), __t20 as i64 as u64], &[]).0 as i32)
                    } {
                        1i32 => {
                            {
                                let __r = {
                                let __t21: u32 = this;
                                let __t22: Ps2F32 = m.r_f32((fp + 0x10));
                                let __t23: Ps2F32 = {
                                let __l = (m.r_i64((fp + 8))) as i64;
                                m.call(0x12b410, &[__l as u64], &[]).1
                            };
                                let __t24: i32 = term;
                                (m.call(0x22e2a0, &[rt::sx(__t21), __t24 as i64 as u64], &[__t22, __t23]).0 as i32)
                            };
                                m.leave(fp);
                                return __r;
                            }
                        }
                        2i32 => {
                            {
                                let __r = {
                                let __t25: u32 = this;
                                let __t26: Ps2F32 = m.r_f32((fp + 0x10));
                                let __t27: Ps2F32 = m.r_f32((fp + 0x14));
                                let __t28: i32 = term;
                                (m.call(0x22e2a0, &[rt::sx(__t25), __t28 as i64 as u64], &[__t26, __t27]).0 as i32)
                            };
                                m.leave(fp);
                                return __r;
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    {
        let __r = 0i32;
        m.leave(fp);
        return __r;
    }
}

fn run_22dfd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(reg_value_size_test_22dfd0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i32, rt_arg(int, 2) as i32, rt_arg(int, 3) as i32) as u32), Ps2F32::ZERO)
}

