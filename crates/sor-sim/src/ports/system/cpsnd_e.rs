//! Draft translations of `cpsnd_e` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Rpc_package_Signal` at `0x147880` (36 bytes), from `cpsnd_e/147880_Rpc_package_Signal.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn rpc_package_signal_147880(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    rpc_package_signal_147880_body(&mut m)
}

fn rpc_package_signal_147880_body(m: &mut Mem<'_>) {
    {
        let __t1: i32 = m.r_i32(0x4b1bd8u32);
        {
            let _ = m.call(0x10ed20, &[__t1 as i64 as u64], &[]);
        }
    };
    {
        let __t2: i32 = m.r_i32(0x4b1bd4u32);
        {
            let _ = m.call(0x10ed00, &[__t2 as i64 as u64], &[]);
        }
    };
}

pub(super) fn run_147880(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        rpc_package_signal_147880_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

/// `_CpEEComPublishThread` at `0x1478b0` (1112 bytes), from `cpsnd_e/1478b0__CpEEComPublishThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpeecompublishthread_1478b0(g: &mut dyn Guest, arg: u32) {
    let mut m = Mem::new(g);
    cpeecompublishthread_1478b0_body(&mut m, arg)
}

fn cpeecompublishthread_1478b0_body(m: &mut Mem<'_>, mut arg: u32) {
    let mut sifret: i32 = 0i32;
    let mut rpc_command: u32 = 0u32;
    let mut data: u32 = 0u32;
    'l0: while true {
        m.step();
        let _ = {
            let __t1: i32 = m.r_i32(0x4b1bd4u32);
            (m.call(0x10ed20, &[__t1 as i64 as u64], &[]).0 as i32)
        };
        if ((m.r_i8(0x4b1bc0u32) as i32) == (m.r_i8(0x4b1bc4u32) as i32)) {
            let _ = {
                let __t2: i32 = m.r_i32(0x4b1bd8u32);
                (m.call(0x10ed00, &[__t2 as i64 as u64], &[]).0 as i32)
            };
            continue 'l0;
        }
        let _ = {
            let __t3: i32 = m.r_i32(0x4b1bdcu32);
            (m.call(0x10ec70, &[__t3 as i64 as u64], &[]).0 as i32)
        };
        'l1: while ((m.r_i8(0x4b1bc0u32) as i32) != (m.r_i8(0x4b1bc4u32) as i32)) {
            m.step();
            'l2: while ({
                let __t4: u32 = 0x4c91d0u32;
                (m.call(0x112e28, &[rt::sx(__t4)], &[]).0 as i32)
            } == 1i32)
            {
                m.step();
                cpeecompublishthread_1478b0__cpdelaythread(m);
            }
            rpc_command = ({
                let __a = 0x4c9260u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(4));
                m.r_i32(__a)
            } as u32);
            data = 0x4c92e0u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(0x320));
            's2: {
                match (rpc_command & 0xffff0000u32) {
                    327680u32 => {
                        sifret = {
                            let __t5: u32 = 0x4c91d0u32;
                            let __t6: u32 = rpc_command;
                            let __t7: u32 = 0u32;
                            let __t8: u32 = data;
                            let __t9: i32 = 0i32;
                            let __t10: u32 = 0x4d2bc0u32;
                            let __t11: i32 = 0x320i32;
                            let __t12: u32 = 0x0u32;
                            let __t13: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t5),
                                    rt::sx(__t6),
                                    rt::sx(__t7),
                                    rt::sx(__t8),
                                    __t9 as i64 as u64,
                                    rt::sx(__t10),
                                    __t11 as i64 as u64,
                                    rt::sx(__t12),
                                    rt::sx(__t13),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    1245184u32 => {
                        sifret = {
                            let __t14: u32 = 0x4c91d0u32;
                            let __t15: u32 = rpc_command;
                            let __t16: u32 = 0u32;
                            let __t17: u32 = data;
                            let __t18: i32 = 0i32;
                            let __t19: u32 = 0x4d2bc0u32;
                            let __t20: i32 = 28i32;
                            let __t21: u32 = 0x0u32;
                            let __t22: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t14),
                                    rt::sx(__t15),
                                    rt::sx(__t16),
                                    rt::sx(__t17),
                                    __t18 as i64 as u64,
                                    rt::sx(__t19),
                                    __t20 as i64 as u64,
                                    rt::sx(__t21),
                                    rt::sx(__t22),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    2818048u32 | 1179648u32 | 65536u32 | 131072u32 => {
                        sifret = {
                            let __t23: u32 = 0x4c91d0u32;
                            let __t24: u32 = rpc_command;
                            let __t25: u32 = 0u32;
                            let __t26: u32 = data;
                            let __t27: i32 = 0i32;
                            let __t28: u32 = 0x4d2bc0u32;
                            let __t29: i32 = 4i32;
                            let __t30: u32 = 0x0u32;
                            let __t31: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t23),
                                    rt::sx(__t24),
                                    rt::sx(__t25),
                                    rt::sx(__t26),
                                    __t27 as i64 as u64,
                                    rt::sx(__t28),
                                    __t29 as i64 as u64,
                                    rt::sx(__t30),
                                    rt::sx(__t31),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    655360u32 => {
                        sifret = {
                            let __t32: u32 = 0x4c91d0u32;
                            let __t33: u32 = rpc_command;
                            let __t34: u32 = 0u32;
                            let __t35: u32 = data;
                            let __t36: i32 = 0x320i32;
                            let __t37: u32 = 0x4d2bc0u32;
                            let __t38: i32 = 4i32;
                            let __t39: u32 = 0x0u32;
                            let __t40: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                    rt::sx(__t34),
                                    rt::sx(__t35),
                                    __t36 as i64 as u64,
                                    rt::sx(__t37),
                                    __t38 as i64 as u64,
                                    rt::sx(__t39),
                                    rt::sx(__t40),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    2490368u32 | 2555904u32 | 2949120u32 => {
                        sifret = {
                            let __t41: u32 = 0x4c91d0u32;
                            let __t42: u32 = rpc_command;
                            let __t43: u32 = 0u32;
                            let __t44: u32 = data;
                            let __t45: i32 = 0x320i32;
                            let __t46: u32 = 0x4d2bc0u32;
                            let __t47: i32 = 4i32;
                            let __t48: u32 = 0x0u32;
                            let __t49: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t41),
                                    rt::sx(__t42),
                                    rt::sx(__t43),
                                    rt::sx(__t44),
                                    __t45 as i64 as u64,
                                    rt::sx(__t46),
                                    __t47 as i64 as u64,
                                    rt::sx(__t48),
                                    rt::sx(__t49),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    0u32 | 2621440u32 | 2686976u32 | 2752512u32 | 2883584u32 | 3014656u32
                    | 3211264u32 => {
                        sifret = {
                            let __t50: u32 = 0x4c91d0u32;
                            let __t51: u32 = rpc_command;
                            let __t52: u32 = 0u32;
                            let __t53: u32 = data;
                            let __t54: i32 = 0i32;
                            let __t55: u32 = 0x4d2bc0u32;
                            let __t56: i32 = 4i32;
                            let __t57: u32 = 0x0u32;
                            let __t58: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t50),
                                    rt::sx(__t51),
                                    rt::sx(__t52),
                                    rt::sx(__t53),
                                    __t54 as i64 as u64,
                                    rt::sx(__t55),
                                    __t56 as i64 as u64,
                                    rt::sx(__t57),
                                    rt::sx(__t58),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    3145728u32 => {
                        sifret = {
                            let __t59: u32 = 0x4c91d0u32;
                            let __t60: u32 = rpc_command;
                            let __t61: u32 = 0u32;
                            let __t62: u32 = data;
                            let __t63: i32 = 0x320i32;
                            let __t64: u32 = 0x4d2bc0u32;
                            let __t65: i32 = 4i32;
                            let __t66: u32 = 0x0u32;
                            let __t67: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t59),
                                    rt::sx(__t60),
                                    rt::sx(__t61),
                                    rt::sx(__t62),
                                    __t63 as i64 as u64,
                                    rt::sx(__t64),
                                    __t65 as i64 as u64,
                                    rt::sx(__t66),
                                    rt::sx(__t67),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    _ => {
                        sifret = {
                            let __t68: u32 = 0x4c91d0u32;
                            let __t69: u32 = rpc_command;
                            let __t70: u32 = 0u32;
                            let __t71: u32 = data;
                            let __t72: i32 = 0x320i32;
                            let __t73: u32 = 0x4d2bc0u32;
                            let __t74: i32 = 4i32;
                            let __t75: u32 = 0x0u32;
                            let __t76: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t68),
                                    rt::sx(__t69),
                                    rt::sx(__t70),
                                    rt::sx(__t71),
                                    __t72 as i64 as u64,
                                    rt::sx(__t73),
                                    __t74 as i64 as u64,
                                    rt::sx(__t75),
                                    rt::sx(__t76),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                }
            }
            if (sifret < 0i32) {
                {
                    let __t77: u32 = 0x49db40u32;
                    let __t78: i32 = sifret;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t77), __t78 as i64 as u64], &[]);
                    }
                };
            }
            let _ = {
                let __t79: u32 =
                    0x4c92e0u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(0x320));
                let __t80: i32 = 0i32;
                let __t81: u32 = 0x320u32;
                (m.call(
                    0x125d58,
                    &[rt::sx(__t79), __t80 as i64 as u64, rt::sx(__t81)],
                    &[],
                )
                .0 as u32)
            };
            {
                let __a = 0x4c9260u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(4));
                let __v = 0i32;
                m.w_i32(__a, __v);
            }
            {
                let __a = 0x4b1bc4u32;
                let __v = ((m.r_i8(0x4b1bc4u32) as i32).wrapping_add(1i32) as i8);
                m.w_i8(__a, __v);
            }
            if ((m.r_i8(0x4b1bc4u32) as i32) >= 32i32) {
                m.w_i8(0x4b1bc4u32, 0i8);
            }
            if ((m.r_i8(0x4b1bc0u32) as i32) == (m.r_i8(0x4b1bc4u32) as i32)) {
                let _ = {
                    let __t82: u32 = 0x4c91d0u32;
                    let __t83: u32 = 0xff0000u32;
                    let __t84: u32 = 0u32;
                    let __t85: u32 = data;
                    let __t86: i32 = 0i32;
                    let __t87: u32 = 0x4d2bc0u32;
                    let __t88: i32 = 4i32;
                    let __t89: u32 = 0x0u32;
                    let __t90: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t82),
                            rt::sx(__t83),
                            rt::sx(__t84),
                            rt::sx(__t85),
                            __t86 as i64 as u64,
                            rt::sx(__t87),
                            __t88 as i64 as u64,
                            rt::sx(__t89),
                            rt::sx(__t90),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                let _ = {
                    let __t91: i32 = m.r_i32(0x4b1bd8u32);
                    (m.call(0x10ed00, &[__t91 as i64 as u64], &[]).0 as i32)
                };
            }
        }
        let _ = {
            let __t92: i32 = m.r_i32(0x4b1bdcu32);
            (m.call(0x10ec50, &[__t92 as i64 as u64], &[]).0 as i32)
        };
    }
}

fn cpeecompublishthread_1478b0__cpdelaythread(m: &mut Mem<'_>) {
    let fp = m.enter(0x18);
    {
        let __t1: u32 = 0x49dae0u32;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t1)], &[]);
        }
    };
    m.w_i32((fp + 0).wrapping_add(8 /* SEMA_PARAM::init_count */), 0i32);
    m.w_i32((fp + 0).wrapping_add(4 /* SEMA_PARAM::max_count */), 1i32);
    {
        let __a = 0x4b1be8u32;
        let __v = {
            let __t2: u32 = (fp + 0);
            (super::lcall(m, fp, 0x18, 0x10ece0, &[rt::sx(__t2)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    if (m.r_i32(0x4b1be8u32) >= 0i32) {
        let _ = {
            let __t3: i32 = 1i32;
            let __t4: u32 = 0x149260u32;
            let __t5: u32 = 0x0u32;
            (m.call(
                0x10ea60,
                &[__t3 as i64 as u64, rt::sx(__t4), rt::sx(__t5)],
                &[],
            )
            .0 as i32)
        };
        let _ = {
            let __t6: i32 = m.r_i32(0x4b1be8u32);
            (m.call(0x10ed20, &[__t6 as i64 as u64], &[]).0 as i32)
        };
        let _ = {
            let __t7: i32 = m.r_i32(0x4b1be8u32);
            (m.call(0x10ecf0, &[__t7 as i64 as u64], &[]).0 as i32)
        };
    }
    m.leave(fp);
}

pub(super) fn run_1478b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cpeecompublishthread_1478b0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `CpCreateEEComPublishThread` at `0x147d10` (512 bytes), from `cpsnd_e/147d10_CpCreateEEComPublishThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpcreateeecompublishthread_147d10(g: &mut dyn Guest, prio: i32, stacksize: i32) {
    let mut m = Mem::new(g);
    cpcreateeecompublishthread_147d10_body(&mut m, prio, stacksize)
}

fn cpcreateeecompublishthread_147d10_body(m: &mut Mem<'_>, mut prio: i32, mut stacksize: i32) {
    let mut i: i32 = 0i32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 32i32) {
            break;
        }
        m.w_i32(0x4c9260u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
        let _ = {
            let __t1: u32 = 0x4c92e0u32.wrapping_add((i as u32).wrapping_mul(0x320));
            let __t2: i32 = 0i32;
            let __t3: u32 = 0x320u32;
            (m.call(
                0x125d58,
                &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
                &[],
            )
            .0 as u32)
        };
        i = i.wrapping_add(1i32);
    }
    m.w_u8(0x4b1bc0u32, 0u8);
    m.w_u8(0x4b1bc4u32, 0u8);
    m.w_i32(
        0x4d17c0u32.wrapping_add(8 /* SEMA_PARAM::init_count */),
        0i32,
    );
    m.w_i32(
        0x4d17c0u32.wrapping_add(4 /* SEMA_PARAM::max_count */),
        1i32,
    );
    {
        let __a = 0x4b1bd4u32;
        let __v = {
            let __t4: u32 = 0x4d17c0u32;
            (m.call(0x10ece0, &[rt::sx(__t4)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    m.w_i32(
        0x4d17e0u32.wrapping_add(8 /* SEMA_PARAM::init_count */),
        1i32,
    );
    m.w_i32(
        0x4d17e0u32.wrapping_add(4 /* SEMA_PARAM::max_count */),
        1i32,
    );
    {
        let __a = 0x4b1bd8u32;
        let __v = {
            let __t5: u32 = 0x4d17e0u32;
            (m.call(0x10ece0, &[rt::sx(__t5)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    m.w_i32(
        0x4d0760u32.wrapping_add(0x14 /* THREAD_PARAM::initPriority */),
        prio,
    );
    m.w_u32(
        0x4d0760u32.wrapping_add(4 /* THREAD_PARAM::func */),
        0x1478b0u32,
    );
    m.w_u32(
        0x4d0760u32.wrapping_add(8 /* THREAD_PARAM::stack */),
        0x4d07c0u32,
    );
    m.w_u32(
        0x4d0760u32.wrapping_add(0x10 /* THREAD_PARAM::gpReg */),
        0x4b8a70u32,
    );
    m.w_i32(
        0x4d0760u32.wrapping_add(0xc /* THREAD_PARAM::stackSize */),
        stacksize,
    );
    m.w_u32(
        0x4d0760u32.wrapping_add(0x20 /* THREAD_PARAM::option */),
        0u32,
    );
    {
        let __a = 0x4b1bd0u32;
        let __v = {
            let __t6: u32 = 0x4d0760u32;
            (m.call(0x10eae0, &[rt::sx(__t6)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    if (m.r_i32(0x4b1bd0u32) < 0i32) {
        {
            let __t7: u32 = 0x49db90u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t7)], &[]);
            }
        };
        return;
    }
    let _ = {
        let __t8: i32 = m.r_i32(0x4b1bd0u32);
        let __t9: u32 = 0x0u32;
        (m.call(0x10fe20, &[__t8 as i64 as u64, rt::sx(__t9)], &[]).0 as i32)
    };
    m.w_i32(
        0x4d2840u32.wrapping_add(8 /* SEMA_PARAM::init_count */),
        0i32,
    );
    m.w_i32(
        0x4d2840u32.wrapping_add(4 /* SEMA_PARAM::max_count */),
        1i32,
    );
    {
        let __a = 0x4b1be0u32;
        let __v = {
            let __t10: u32 = 0x4d2840u32;
            (m.call(0x10ece0, &[rt::sx(__t10)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    m.w_i32(
        0x4d1800u32.wrapping_add(0xc /* THREAD_PARAM::stackSize */),
        stacksize,
    );
    m.w_u32(
        0x4d1800u32.wrapping_add(4 /* THREAD_PARAM::func */),
        0x147860u32,
    );
    m.w_u32(
        0x4d1800u32.wrapping_add(8 /* THREAD_PARAM::stack */),
        0x4d1840u32,
    );
    m.w_u32(
        0x4d1800u32.wrapping_add(0x10 /* THREAD_PARAM::gpReg */),
        0x4b8a70u32,
    );
    m.w_i32(
        0x4d1800u32.wrapping_add(0x14 /* THREAD_PARAM::initPriority */),
        8i32,
    );
    m.w_u32(
        0x4d1800u32.wrapping_add(0x20 /* THREAD_PARAM::option */),
        0u32,
    );
    {
        let __a = 0x4b1bdcu32;
        let __v = {
            let __t11: u32 = 0x4d1800u32;
            (m.call(0x10eae0, &[rt::sx(__t11)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    if (m.r_i32(0x4b1bdcu32) < 0i32) {
        {
            let __t12: u32 = 0x49db90u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t12)], &[]);
            }
        };
        return;
    }
    let _ = {
        let __t13: i32 = m.r_i32(0x4b1bdcu32);
        let __t14: u32 = 0x0u32;
        (m.call(0x10fe20, &[__t13 as i64 as u64, rt::sx(__t14)], &[])
            .0 as i32)
    };
    let _ = {
        let __t15: i32 = m.r_i32(0x4b1bdcu32);
        (m.call(0x10ec50, &[__t15 as i64 as u64], &[]).0 as i32)
    };
}

pub(super) fn run_147d10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cpcreateeecompublishthread_147d10_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `_CpDivideEECom` at `0x147f10` (340 bytes), from `cpsnd_e/147f10__CpDivideEECom.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpdivideeecom_147f10(g: &mut dyn Guest, com: u32, data: u32, _arg2: i32) -> u32 {
    let mut m = Mem::new(g);
    cpdivideeecom_147f10_body(&mut m, com, data, _arg2)
}

fn cpdivideeecom_147f10_body(m: &mut Mem<'_>, mut com: u32, mut data: u32, mut _arg2: i32) -> u32 {
    let mut retPtr: u32 = 0u32;
    let mut p: u32 = 0u32;
    retPtr = 0x0u32;
    's0: {
        match (com & 0xffff0000u32) {
            65536u32 => {
                p = data;
                if ((m.r_u16(0x4b1be4u32) as i32) == 1i32) {
                    retPtr = (m.r_u32(p.wrapping_add(off!(jamloadsetcom, arg_1))) as u32);
                } else {
                    {
                        let __a = 0x4b1bf0u32;
                        let __v = {
                            let __t1: u32 = m.r_u32(p.wrapping_add(off!(jamloadsetcom, arg_1)));
                            let __t2: u32 = m.r_u32(p.wrapping_add(off!(jamloadsetcom, arg_2)));
                            let __t3: u32 = m.r_u32(p.wrapping_add(off!(jamloadsetcom, arg_3)));
                            let __t4: u32 = m.r_u32(p.wrapping_add(off!(jamloadsetcom, arg_4)));
                            let __t5: u32 = m.r_u32(p.wrapping_add(off!(jamloadsetcom, arg_5)));
                            (m.call(
                                0x1482b0,
                                &[
                                    rt::sx(__t1),
                                    rt::sx(__t2),
                                    rt::sx(__t3),
                                    rt::sx(__t4),
                                    rt::sx(__t5),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    retPtr = 0x4b1bf0u32;
                }
            }
            131072u32 => {
                {
                    let __a = (((0x4c9140u32 as u32) | 0x20000000u32) as u32)
                        .wrapping_add(0x30 /* EE_STAT::m30 */);
                    let __v = m.r_u32(data.wrapping_add(off!(jamloadsetcom, arg_1)));
                    m.w_u32(__a, __v);
                }
                m.w_i32(0x4b1bf0u32, 0i32);
                retPtr = 0x4b1bf0u32;
            }
            196608u32 => {
                {
                    let __a = (((0x4c9140u32 as u32) | 0x20000000u32) as u32)
                        .wrapping_add(0x20 /* EE_STAT::m20 */);
                    let __v = m.r_u32(data.wrapping_add(off!(jamloadsetcom, arg_1)));
                    m.w_u32(__a, __v);
                }
                m.w_i32(0x4b1bf0u32, 0i32);
                retPtr = 0x4b1bf0u32;
            }
            262144u32 => {
                {
                    let __a = (((0x4c9140u32 as u32) | 0x20000000u32) as u32)
                        .wrapping_add(0x40 /* EE_STAT::m40 */);
                    let __v = m.r_u32(data.wrapping_add(off!(jamloadsetcom, arg_1)));
                    m.w_u32(__a, __v);
                }
                m.w_i32(0x4b1bf0u32, 0i32);
                retPtr = 0x4b1bf0u32;
            }
            327680u32 => {
                {
                    let __a = (((0x4c9140u32 as u32) | 0x20000000u32) as u32)
                        .wrapping_add(0x50 /* EE_STAT::m50 */);
                    let __v = m.r_u32(data.wrapping_add(off!(jamloadsetcom, arg_1)));
                    m.w_u32(__a, __v);
                }
                m.w_i32(0x4b1bf0u32, 0i32);
                retPtr = 0x4b1bf0u32;
            }
            _ => {
                {
                    let __t6: u32 = 0x49dbd0u32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t6)], &[]);
                    }
                };
            }
        }
    }
    return retPtr;
}

pub(super) fn run_147f10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cpdivideeecom_147f10_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::jamloadsetcom, arg_1) == 0x8);
    assert!(core::mem::offset_of!(sor_types::jamloadsetcom, arg_2) == 0xc);
    assert!(core::mem::offset_of!(sor_types::jamloadsetcom, arg_3) == 0x10);
    assert!(core::mem::offset_of!(sor_types::jamloadsetcom, arg_4) == 0x14);
    assert!(core::mem::offset_of!(sor_types::jamloadsetcom, arg_5) == 0x18);
};

/// `_CpEEComReceiveThread` at `0x148070` (100 bytes), from `cpsnd_e/148070__CpEEComReceiveThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpeecomreceivethread_148070(g: &mut dyn Guest, arg: u32) {
    let mut m = Mem::new(g);
    cpeecomreceivethread_148070_body(&mut m, arg)
}

fn cpeecomreceivethread_148070_body(m: &mut Mem<'_>, mut arg: u32) {
    {
        let __t1: u32 = 0x4d3560u32;
        let __t2: i32 = m.r_i32(0x4b1bc8u32);
        {
            let _ = m.call(0x112e68, &[rt::sx(__t1), __t2 as i64 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4d3580u32;
        let __t4: i32 = 0x77777779i32;
        let __t5: u32 = 0x147f10u32;
        let __t6: u32 = 0x4d2880u32;
        let __t7: i32 = 0i32;
        let __t8: i32 = 0i32;
        let __t9: u32 = 0x4d3560u32;
        {
            let _ = m.call(
                0x112f00,
                &[
                    rt::sx(__t3),
                    __t4 as i64 as u64,
                    rt::sx(__t5),
                    rt::sx(__t6),
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                    rt::sx(__t9),
                ],
                &[],
            );
        }
    };
    {
        let __t10: u32 = 0x4d3560u32;
        {
            let _ = m.call(0x113318, &[rt::sx(__t10)], &[]);
        }
    };
}

pub(super) fn run_148070(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cpeecomreceivethread_148070_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `CpCheckEE_IOPComEnd` at `0x148130` (380 bytes), from `cpsnd_e/148130_CpCheckEE_IOPComEnd.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpcheckee_iopcomend_148130(g: &mut dyn Guest, com: i32, mode: i32) -> i32 {
    let mut m = Mem::new(g);
    cpcheckee_iopcomend_148130_body(&mut m, com, mode)
}

fn cpcheckee_iopcomend_148130_body(m: &mut Mem<'_>, mut com: i32, mut mode: i32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut r: i32 = 0i32;
    let mut r_2: i32 = 0i32;
    ret = (-1i32);
    's0: {
        match com {
            1048576i32 => {
                if (mode == 0i32) {
                    'l1: loop {
                        m.step();
                        'c1: {
                            ();
                            ();
                            ();
                            ();
                            if !((m.r_u32((((0x4c91c0u32 as u32) | 0x20000000u32) as u32)) & 1u32)
                                != 0)
                            {
                                ret = 0i32;
                            } else {
                                ret = 1i32;
                            }
                        }
                        if !(ret != 0) {
                            break;
                        }
                    }
                } else {
                    if !((m.r_u32((((0x4c91c0u32 as u32) | 0x20000000u32) as u32)) & 1u32) != 0) {
                        r = 0i32;
                    } else {
                        r = 1i32;
                    }
                    ret = r;
                }
            }
            1114112i32 => {
                if (mode == 0i32) {
                    'l1: loop {
                        m.step();
                        'c1: {
                            ();
                            ();
                            ();
                            ();
                            if !((m.r_u32((((0x4c91c0u32 as u32) | 0x20000000u32) as u32)) & 2u32)
                                != 0)
                            {
                                ret = 0i32;
                            } else {
                                ret = 1i32;
                            }
                        }
                        if !(ret != 0) {
                            break;
                        }
                    }
                } else {
                    if !((m.r_u32((((0x4c91c0u32 as u32) | 0x20000000u32) as u32)) & 2u32) != 0) {
                        r_2 = 0i32;
                    } else {
                        r_2 = 1i32;
                    }
                    ret = r_2;
                }
            }
            _ => {
                {
                    let __t1: u32 = 0x49dc00u32;
                    let __t2: u32 = ((com as u32) & 0xffff0000u32);
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t1), rt::sx(__t2)], &[]);
                    }
                };
            }
        }
    }
    return ret;
}

pub(super) fn run_148130(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cpcheckee_iopcomend_148130_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `CpSifDmaTransEEToIOP` at `0x1482b0` (520 bytes), from `cpsnd_e/1482b0_CpSifDmaTransEEToIOP.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpsifdmatranseetoiop_1482b0(
    g: &mut dyn Guest,
    src: u32,
    dst: u32,
    size: u32,
    mod_: u32,
    mode: u32,
) -> i32 {
    let mut m = Mem::new(g);
    cpsifdmatranseetoiop_1482b0_body(&mut m, src, dst, size, mod_, mode)
}

fn cpsifdmatranseetoiop_1482b0_body(
    m: &mut Mem<'_>,
    mut src: u32,
    mut dst: u32,
    mut size: u32,
    mut mod_: u32,
    mut mode: u32,
) -> i32 {
    let mut ret: i32 = 0i32;
    let mut sifret: i32 = 0i32;
    let mut __pc = 0u32;
    'f: loop {
        m.step();
        match __pc {
            0 => {
                ret = 0i32;
                if (size > 0xffff0u32) {
                    {
                        let __t1: u32 = 0x49dc40u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t1)], &[]);
                        }
                    };
                    ret = (-1i32);
                } else {
                    's0: {
                        match mode {
                            0u32 => 'l1: loop {
                                m.step();
                                'c1: {
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, data)),
                                        src,
                                    );
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, addr)),
                                        dst,
                                    );
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, size)),
                                        size,
                                    );
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, mode)),
                                        mod_,
                                    );
                                    {
                                        let __t2: u32 = (src as u32);
                                        let __t3: u32 = (src.wrapping_add(size) as u32);
                                        {
                                            let _ = m.call(
                                                0x10f5d8,
                                                &[rt::sx(__t2), rt::sx(__t3)],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __a = 0x4b1bb4u32;
                                        let __v = {
                                            let __t4: u32 = 0x4c9100u32;
                                            let __t5: i32 = 1i32;
                                            (m.call(
                                                0x10f0a0,
                                                &[rt::sx(__t4), __t5 as i64 as u64],
                                                &[],
                                            )
                                            .0 as u32)
                                        };
                                        m.w_u32(__a, __v);
                                    }
                                }
                                if !(m.r_u32(0x4b1bb4u32) == 0u32) {
                                    break;
                                }
                            },
                            1u32 => 'l1: loop {
                                m.step();
                                'c1: {
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, data)),
                                        src,
                                    );
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, addr)),
                                        dst,
                                    );
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, size)),
                                        size,
                                    );
                                    m.w_u32(
                                        0x4c9100u32.wrapping_add(off!(sceSifDmaData, mode)),
                                        mod_,
                                    );
                                    {
                                        let __t6: u32 = (src as u32);
                                        let __t7: u32 = (src.wrapping_add(size) as u32);
                                        {
                                            let _ = m.call(
                                                0x10f658,
                                                &[rt::sx(__t6), rt::sx(__t7)],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __a = 0x4b1bb4u32;
                                        let __v = {
                                            let __t8: u32 = 0x4c9100u32;
                                            let __t9: i32 = 1i32;
                                            (m.call(
                                                0x10f0b0,
                                                &[rt::sx(__t8), __t9 as i64 as u64],
                                                &[],
                                            )
                                            .0 as u32)
                                        };
                                        m.w_u32(__a, __v);
                                    }
                                }
                                if !(m.r_u32(0x4b1bb4u32) == 0u32) {
                                    break;
                                }
                            },
                            _ => {
                                {
                                    let __t10: u32 = 0x49dc80u32;
                                    {
                                        let _ = m.call(0x126f60, &[rt::sx(__t10)], &[]);
                                    }
                                };
                                ret = (-2i32);
                                __pc = 1;
                                continue 'f;
                            }
                        }
                    }
                    if (m.r_u32(0x4b1bb4u32) == 0u32) {
                        {
                            let __t11: u32 = 0x49dcc0u32;
                            {
                                let _ = m.call(0x126f60, &[rt::sx(__t11)], &[]);
                            }
                        };
                        ret = (-3i32);
                        __pc = 1;
                        continue 'f;
                    }
                    'l0: loop {
                        m.step();
                        'c0: {
                            's1: {
                                match mode {
                                    0u32 => {
                                        sifret = {
                                            let __t12: u32 = m.r_u32(0x4b1bb4u32);
                                            (m.call(0x10f080, &[rt::sx(__t12)], &[]).0 as i32)
                                        };
                                    }
                                    1u32 => {
                                        sifret = {
                                            let __t13: u32 = m.r_u32(0x4b1bb4u32);
                                            (m.call(0x10f090, &[rt::sx(__t13)], &[]).0 as i32)
                                        };
                                    }
                                    _ => {
                                        {
                                            let __t14: u32 = 0x49dc80u32;
                                            {
                                                let _ = m.call(0x126f60, &[rt::sx(__t14)], &[]);
                                            }
                                        };
                                        ret = (-4i32);
                                        __pc = 1;
                                        continue 'f;
                                    }
                                }
                            }
                        }
                        if !(sifret >= 0i32) {
                            break;
                        }
                    }
                }
                __pc = 1;
            }
            _ => {
                return ret;
            }
        }
    }
}

pub(super) fn run_1482b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cpsifdmatranseetoiop_1482b0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
            rt_arg(int, 4) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, addr) == 0x4);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, data) == 0x0);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, mode) == 0xc);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, size) == 0x8);
};

/// `CpCall_IOPSndDriver_3` at `0x1484c0` (872 bytes), from `cpsnd_e/1484c0_CpCall_IOPSndDriver_3.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpcall_iopsnddriver_3_1484c0(g: &mut dyn Guest, command: u32, data: u32) -> u32 {
    let mut m = Mem::new(g);
    cpcall_iopsnddriver_3_1484c0_body(&mut m, command, data)
}

fn cpcall_iopsnddriver_3_1484c0_body(m: &mut Mem<'_>, mut command: u32, mut data: u32) -> u32 {
    let fp = m.enter(0x48);
    if (!(data != 0) && !(command != 0)) {
        return 0x0u32;
    }
    's0: {
        match (command & 0xffff0000u32) {
            1048576u32 | 1114112u32 => {
                'l1: while ({
                    let __t1: u32 = 0x4c9230u32;
                    (m.call(0x112e28, &[rt::sx(__t1)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t2: u32 = 0x49dd00u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t2)], &[]);
                        }
                    };
                    m.w_i32((fp + 0).wrapping_add(8 /* SEMA_PARAM::initCount */), 0i32);
                    m.w_i32((fp + 0).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t3: u32 = (fp + 0);
                            (super::lcall(m, fp, 0x48, 0x10ece0, &[rt::sx(__t3)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t4: i32 = 1i32;
                            let __t5: u32 = 0x149260u32;
                            let __t6: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t4 as i64 as u64, rt::sx(__t5), rt::sx(__t6)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t7: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t7 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t8: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t8 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                's1: {
                    match (command & 0xffff0000u32) {
                        1048576u32 => {
                            {
                                let __t9 = (((0x4c91c0u32 as u32) | 0x20000000u32) as u32);
                                {
                                    let __a = __t9;
                                    let __v = (m.r_u32(__t9) | 1u32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            m.w_u32(0x4b1becu32, 0x148110u32);
                        }
                        1114112u32 => {
                            {
                                let __t10 = (((0x4c91c0u32 as u32) | 0x20000000u32) as u32);
                                {
                                    let __a = __t10;
                                    let __v = (m.r_u32(__t10) | 2u32);
                                    m.w_u32(__a, __v);
                                }
                            }
                            m.w_u32(0x4b1becu32, 0x1480f0u32);
                        }
                        _ => {}
                    }
                }
                'l1: while ({
                    let __t11: u32 = 0x4c9230u32;
                    let __t12: u32 = command;
                    let __t13: u32 = 0u32;
                    let __t14: u32 = data;
                    let __t15: i32 = 0x320i32;
                    let __t16: u32 = 0x4d3240u32;
                    let __t17: i32 = 4i32;
                    let __t18: u32 = m.r_u32(0x4b1becu32);
                    let __t19: u32 = (((0x4c91c0u32 as u32) | 0x20000000u32) as u32);
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t11),
                            rt::sx(__t12),
                            rt::sx(__t13),
                            rt::sx(__t14),
                            __t15 as i64 as u64,
                            rt::sx(__t16),
                            __t17 as i64 as u64,
                            rt::sx(__t18),
                            rt::sx(__t19),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
                {
                    let __r = 0x4d3240u32;
                    m.leave(fp);
                    return __r;
                }
            }
            589824u32 => {
                'l1: while ({
                    let __t20: u32 = 0x4c9230u32;
                    (m.call(0x112e28, &[rt::sx(__t20)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t21: u32 = 0x49dd00u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t21)], &[]);
                        }
                    };
                    m.w_i32(
                        (fp + 0x18).wrapping_add(8 /* SEMA_PARAM::initCount */),
                        0i32,
                    );
                    m.w_i32((fp + 0x18).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t22: u32 = (fp + 0x18);
                            (super::lcall(m, fp, 0x48, 0x10ece0, &[rt::sx(__t22)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t23: i32 = 1i32;
                            let __t24: u32 = 0x149260u32;
                            let __t25: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t23 as i64 as u64, rt::sx(__t24), rt::sx(__t25)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t26: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t26 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t27: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t27 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t28: u32 = 0x4c9230u32;
                    let __t29: u32 = command;
                    let __t30: u32 = 0u32;
                    let __t31: u32 = data;
                    let __t32: i32 = 0x320i32;
                    let __t33: u32 = 0x4d3240u32;
                    let __t34: i32 = 4i32;
                    let __t35: u32 = 0x0u32;
                    let __t36: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t28),
                            rt::sx(__t29),
                            rt::sx(__t30),
                            rt::sx(__t31),
                            __t32 as i64 as u64,
                            rt::sx(__t33),
                            __t34 as i64 as u64,
                            rt::sx(__t35),
                            rt::sx(__t36),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
            }
            16646144u32 => {
                'l1: while ({
                    let __t37: u32 = 0x4c9230u32;
                    (m.call(0x112e28, &[rt::sx(__t37)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t38: u32 = 0x49dd00u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t38)], &[]);
                        }
                    };
                    m.w_i32(
                        (fp + 0x30).wrapping_add(8 /* SEMA_PARAM::initCount */),
                        0i32,
                    );
                    m.w_i32((fp + 0x30).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t39: u32 = (fp + 0x30);
                            (super::lcall(m, fp, 0x48, 0x10ece0, &[rt::sx(__t39)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t40: i32 = 1i32;
                            let __t41: u32 = 0x149260u32;
                            let __t42: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t40 as i64 as u64, rt::sx(__t41), rt::sx(__t42)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t43: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t43 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t44: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t44 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t45: u32 = 0x4c9230u32;
                    let __t46: u32 = command;
                    let __t47: u32 = 0u32;
                    let __t48: u32 = 0x0u32;
                    let __t49: i32 = 0i32;
                    let __t50: u32 = 0x4d3240u32;
                    let __t51: i32 = 4i32;
                    let __t52: u32 = 0x0u32;
                    let __t53: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t45),
                            rt::sx(__t46),
                            rt::sx(__t47),
                            rt::sx(__t48),
                            __t49 as i64 as u64,
                            rt::sx(__t50),
                            __t51 as i64 as u64,
                            rt::sx(__t52),
                            rt::sx(__t53),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
            }
            _ => {
                {
                    let __t54: u32 = 0x49dd60u32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t54)], &[]);
                    }
                };
            }
        }
    }
    {
        let __r = 0x4d3240u32;
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_1484c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cpcall_iopsnddriver_3_1484c0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `CpCall_IOPSndDriver_2` at `0x148830` (1380 bytes), from `cpsnd_e/148830_CpCall_IOPSndDriver_2.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpcall_iopsnddriver_2_148830(g: &mut dyn Guest, command: u32, data: u32) -> u32 {
    let mut m = Mem::new(g);
    cpcall_iopsnddriver_2_148830_body(&mut m, command, data)
}

fn cpcall_iopsnddriver_2_148830_body(m: &mut Mem<'_>, mut command: u32, mut data: u32) -> u32 {
    let fp = m.enter(0x90);
    if (!(data != 0) && !(command != 0)) {
        return 0x0u32;
    }
    's0: {
        match (command & 0xffff0000u32) {
            8388608u32 => {
                'l1: while ({
                    let __t1: u32 = 0x4c9200u32;
                    (m.call(0x112e28, &[rt::sx(__t1)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t2: u32 = 0x49dda0u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t2)], &[]);
                        }
                    };
                    m.w_i32((fp + 0).wrapping_add(8 /* SEMA_PARAM::initCount */), 0i32);
                    m.w_i32((fp + 0).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t3: u32 = (fp + 0);
                            (super::lcall(m, fp, 0x90, 0x10ece0, &[rt::sx(__t3)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t4: i32 = 1i32;
                            let __t5: u32 = 0x149260u32;
                            let __t6: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t4 as i64 as u64, rt::sx(__t5), rt::sx(__t6)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t7: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t7 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t8: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t8 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t9: u32 = 0x4c9200u32;
                    let __t10: u32 = command;
                    let __t11: u32 = 0u32;
                    let __t12: u32 = data;
                    let __t13: i32 = 0i32;
                    let __t14: u32 = 0x4d2f00u32;
                    let __t15: i32 = 4i32;
                    let __t16: u32 = 0x0u32;
                    let __t17: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t9),
                            rt::sx(__t10),
                            rt::sx(__t11),
                            rt::sx(__t12),
                            __t13 as i64 as u64,
                            rt::sx(__t14),
                            __t15 as i64 as u64,
                            rt::sx(__t16),
                            rt::sx(__t17),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
                {
                    let __r = 0x4d2f00u32;
                    m.leave(fp);
                    return __r;
                }
            }
            3211264u32 => {
                'l1: while ({
                    let __t18: u32 = 0x4c9200u32;
                    (m.call(0x112e28, &[rt::sx(__t18)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t19: u32 = 0x49dda0u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t19)], &[]);
                        }
                    };
                    m.w_i32(
                        (fp + 0x18).wrapping_add(8 /* SEMA_PARAM::initCount */),
                        0i32,
                    );
                    m.w_i32((fp + 0x18).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t20: u32 = (fp + 0x18);
                            (super::lcall(m, fp, 0x90, 0x10ece0, &[rt::sx(__t20)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t21: i32 = 1i32;
                            let __t22: u32 = 0x149260u32;
                            let __t23: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t21 as i64 as u64, rt::sx(__t22), rt::sx(__t23)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t24: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t24 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t25: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t25 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t26: u32 = 0x4c9200u32;
                    let __t27: u32 = command;
                    let __t28: u32 = 0u32;
                    let __t29: u32 = data;
                    let __t30: i32 = 0i32;
                    let __t31: u32 = 0x4d2f00u32;
                    let __t32: i32 = 16i32;
                    let __t33: u32 = 0x0u32;
                    let __t34: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t26),
                            rt::sx(__t27),
                            rt::sx(__t28),
                            rt::sx(__t29),
                            __t30 as i64 as u64,
                            rt::sx(__t31),
                            __t32 as i64 as u64,
                            rt::sx(__t33),
                            rt::sx(__t34),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
                {
                    let __r = 0x4d2f00u32;
                    m.leave(fp);
                    return __r;
                }
            }
            262144u32 | 458752u32 | 1310720u32 | 1376256u32 | 393216u32 => {
                'l1: while ({
                    let __t35: u32 = 0x4c9200u32;
                    (m.call(0x112e28, &[rt::sx(__t35)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t36: u32 = 0x49dda0u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t36)], &[]);
                        }
                    };
                    m.w_i32(
                        (fp + 0x30).wrapping_add(8 /* SEMA_PARAM::initCount */),
                        0i32,
                    );
                    m.w_i32((fp + 0x30).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t37: u32 = (fp + 0x30);
                            (super::lcall(m, fp, 0x90, 0x10ece0, &[rt::sx(__t37)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t38: i32 = 1i32;
                            let __t39: u32 = 0x149260u32;
                            let __t40: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t38 as i64 as u64, rt::sx(__t39), rt::sx(__t40)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t41: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t41 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t42: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t42 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t43: u32 = 0x4c9200u32;
                    let __t44: u32 = command;
                    let __t45: u32 = 0u32;
                    let __t46: u32 = data;
                    let __t47: i32 = 0x320i32;
                    let __t48: u32 = 0x4d2f00u32;
                    let __t49: i32 = 4i32;
                    let __t50: u32 = 0x0u32;
                    let __t51: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t43),
                            rt::sx(__t44),
                            rt::sx(__t45),
                            rt::sx(__t46),
                            __t47 as i64 as u64,
                            rt::sx(__t48),
                            __t49 as i64 as u64,
                            rt::sx(__t50),
                            rt::sx(__t51),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
                {
                    let __r = 0x4d2f00u32;
                    m.leave(fp);
                    return __r;
                }
            }
            2490368u32 => {
                'l1: while ({
                    let __t52: u32 = 0x4c9200u32;
                    (m.call(0x112e28, &[rt::sx(__t52)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t53: u32 = 0x49dda0u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t53)], &[]);
                        }
                    };
                    m.w_i32(
                        (fp + 0x48).wrapping_add(8 /* SEMA_PARAM::initCount */),
                        0i32,
                    );
                    m.w_i32((fp + 0x48).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t54: u32 = (fp + 0x48);
                            (super::lcall(m, fp, 0x90, 0x10ece0, &[rt::sx(__t54)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t55: i32 = 1i32;
                            let __t56: u32 = 0x149260u32;
                            let __t57: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t55 as i64 as u64, rt::sx(__t56), rt::sx(__t57)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t58: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t58 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t59: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t59 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t60: u32 = 0x4c9200u32;
                    let __t61: u32 = command;
                    let __t62: u32 = 0u32;
                    let __t63: u32 = data;
                    let __t64: i32 = 136i32;
                    let __t65: u32 = 0x4d2f00u32;
                    let __t66: i32 = 4i32;
                    let __t67: u32 = 0x0u32;
                    let __t68: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t60),
                            rt::sx(__t61),
                            rt::sx(__t62),
                            rt::sx(__t63),
                            __t64 as i64 as u64,
                            rt::sx(__t65),
                            __t66 as i64 as u64,
                            rt::sx(__t67),
                            rt::sx(__t68),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
                {
                    let __r = 0x4d2f00u32;
                    m.leave(fp);
                    return __r;
                }
            }
            2555904u32 => {
                'l1: while ({
                    let __t69: u32 = 0x4c9200u32;
                    (m.call(0x112e28, &[rt::sx(__t69)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t70: u32 = 0x49dda0u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t70)], &[]);
                        }
                    };
                    m.w_i32(
                        (fp + 0x60).wrapping_add(8 /* SEMA_PARAM::initCount */),
                        0i32,
                    );
                    m.w_i32((fp + 0x60).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t71: u32 = (fp + 0x60);
                            (super::lcall(m, fp, 0x90, 0x10ece0, &[rt::sx(__t71)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t72: i32 = 1i32;
                            let __t73: u32 = 0x149260u32;
                            let __t74: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t72 as i64 as u64, rt::sx(__t73), rt::sx(__t74)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t75: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t75 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t76: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t76 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t77: u32 = 0x4c9200u32;
                    let __t78: u32 = command;
                    let __t79: u32 = 0u32;
                    let __t80: u32 = data;
                    let __t81: i32 = 136i32;
                    let __t82: u32 = 0x4d2f00u32;
                    let __t83: i32 = 4i32;
                    let __t84: u32 = 0x1480e0u32;
                    let __t85: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t77),
                            rt::sx(__t78),
                            rt::sx(__t79),
                            rt::sx(__t80),
                            __t81 as i64 as u64,
                            rt::sx(__t82),
                            __t83 as i64 as u64,
                            rt::sx(__t84),
                            rt::sx(__t85),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
            }
            2883584u32 => {
                'l1: while ({
                    let __t86: u32 = 0x4c9200u32;
                    (m.call(0x112e28, &[rt::sx(__t86)], &[]).0 as i32)
                } == 1i32)
                {
                    m.step();
                    {
                        let __t87: u32 = 0x49dda0u32;
                        {
                            let _ = m.call(0x126f60, &[rt::sx(__t87)], &[]);
                        }
                    };
                    m.w_i32(
                        (fp + 0x78).wrapping_add(8 /* SEMA_PARAM::initCount */),
                        0i32,
                    );
                    m.w_i32((fp + 0x78).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
                    {
                        let __a = 0x4b1be8u32;
                        let __v = {
                            let __t88: u32 = (fp + 0x78);
                            (super::lcall(m, fp, 0x90, 0x10ece0, &[rt::sx(__t88)], &[]).0 as i32)
                        };
                        m.w_i32(__a, __v);
                    }
                    if (m.r_i32(0x4b1be8u32) >= 0i32) {
                        let _ = {
                            let __t89: i32 = 1i32;
                            let __t90: u32 = 0x149260u32;
                            let __t91: u32 = 0x0u32;
                            (m.call(
                                0x10ea60,
                                &[__t89 as i64 as u64, rt::sx(__t90), rt::sx(__t91)],
                                &[],
                            )
                            .0 as i32)
                        };
                        let _ = {
                            let __t92: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ed20, &[__t92 as i64 as u64], &[]).0 as i32)
                        };
                        let _ = {
                            let __t93: i32 = m.r_i32(0x4b1be8u32);
                            (m.call(0x10ecf0, &[__t93 as i64 as u64], &[]).0 as i32)
                        };
                    }
                }
                'l1: while ({
                    let __t94: u32 = 0x4c9200u32;
                    let __t95: u32 = command;
                    let __t96: u32 = 0u32;
                    let __t97: u32 = data;
                    let __t98: i32 = 0i32;
                    let __t99: u32 = 0x4d2f00u32;
                    let __t100: i32 = 4i32;
                    let __t101: u32 = 0x0u32;
                    let __t102: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t94),
                            rt::sx(__t95),
                            rt::sx(__t96),
                            rt::sx(__t97),
                            __t98 as i64 as u64,
                            rt::sx(__t99),
                            __t100 as i64 as u64,
                            rt::sx(__t101),
                            rt::sx(__t102),
                        ],
                        &[],
                    )
                    .0 as i32)
                } != 0i32)
                {
                    m.step();
                }
            }
            _ => {
                {
                    let __t103: u32 = 0x49de00u32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t103)], &[]);
                    }
                };
            }
        }
    }
    {
        let __r = 0x4d2f00u32;
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_148830(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cpcall_iopsnddriver_2_148830_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `CpCall_IOPSndDriver` at `0x148da0` (204 bytes), from `cpsnd_e/148da0_CpCall_IOPSndDriver.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpcall_iopsnddriver_148da0(g: &mut dyn Guest, command: u32, data: u32) -> u32 {
    let mut m = Mem::new(g);
    cpcall_iopsnddriver_148da0_body(&mut m, command, data)
}

fn cpcall_iopsnddriver_148da0_body(m: &mut Mem<'_>, mut command: u32, mut data: u32) -> u32 {
    if (!(data != 0) && !(command != 0)) {
        return 0x0u32;
    }
    {
        let __a = 0x4c9260u32.wrapping_add((m.r_i8(0x4b1bc0u32) as u32).wrapping_mul(4));
        let __v = command;
        m.w_u32(__a, __v);
    }
    if (data != 0) {
        {
            let __t1: u32 =
                0x4c92e0u32.wrapping_add((m.r_i8(0x4b1bc0u32) as u32).wrapping_mul(0x320));
            let __t2: u32 = data;
            let __t3: u32 = 0x320u32;
            {
                let _ = m.call(0x125ba0, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)], &[]);
            }
        };
    }
    {
        let __a = 0x4b1bc0u32;
        let __v = ((m.r_i8(0x4b1bc0u32) as i32).wrapping_add(1i32) as i8);
        m.w_i8(__a, __v);
    }
    if ((m.r_i8(0x4b1bc0u32) as i32) >= 32i32) {
        m.w_i8(0x4b1bc0u32, 0i8);
    }
    if ((m.r_i8(0x4b1bc0u32) as i32) == (m.r_i8(0x4b1bc4u32) as i32)) {
        {
            let __t4: u32 = 0x49de40u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t4)], &[]);
            }
        };
        'l0: while true {
            m.step();
        }
    }
    return 0x4d2bc0u32;
}

pub(super) fn run_148da0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cpcall_iopsnddriver_148da0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `CpCreateEEComReceiveThread` at `0x148e70` (204 bytes), from `cpsnd_e/148e70_CpCreateEEComReceiveThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpcreateeecomreceivethread_148e70(g: &mut dyn Guest, prio: i32, stacksize: i32) {
    let mut m = Mem::new(g);
    cpcreateeecomreceivethread_148e70_body(&mut m, prio, stacksize)
}

fn cpcreateeecomreceivethread_148e70_body(m: &mut Mem<'_>, mut prio: i32, mut stacksize: i32) {
    m.w_i32(
        0x4d0740u32.wrapping_add(8 /* SEMA_PARAM::init_count */),
        0i32,
    );
    m.w_i32(
        0x4d0740u32.wrapping_add(4 /* SEMA_PARAM::max_count */),
        1i32,
    );
    {
        let __a = 0x4b1bccu32;
        let __v = {
            let __t1: u32 = 0x4d0740u32;
            (m.call(0x10ece0, &[rt::sx(__t1)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    m.w_i32(
        0x4cf6e0u32.wrapping_add(0xc /* THREAD_PARAM::stackSize */),
        stacksize,
    );
    m.w_u32(
        0x4cf6e0u32.wrapping_add(4 /* THREAD_PARAM::func */),
        0x148070u32,
    );
    m.w_u32(
        0x4cf6e0u32.wrapping_add(8 /* THREAD_PARAM::stack */),
        0x4cf740u32,
    );
    m.w_u32(
        0x4cf6e0u32.wrapping_add(0x10 /* THREAD_PARAM::gpReg */),
        0x4b8a70u32,
    );
    m.w_i32(
        0x4cf6e0u32.wrapping_add(0x14 /* THREAD_PARAM::initPriority */),
        prio,
    );
    m.w_u32(
        0x4cf6e0u32.wrapping_add(0x20 /* THREAD_PARAM::option */),
        0u32,
    );
    {
        let __a = 0x4b1bc8u32;
        let __v = {
            let __t2: u32 = 0x4cf6e0u32;
            (m.call(0x10eae0, &[rt::sx(__t2)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    if (m.r_i32(0x4b1bc8u32) < 0i32) {
        {
            let __t3: u32 = 0x49de80u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t3)], &[]);
            }
        };
    } else {
        let _ = {
            let __t4: i32 = m.r_i32(0x4b1bc8u32);
            let __t5: u32 = 0x0u32;
            (m.call(0x10fe20, &[__t4 as i64 as u64, rt::sx(__t5)], &[]).0 as i32)
        };
    }
}

pub(super) fn run_148e70(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cpcreateeecomreceivethread_148e70_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `CpExchangeTransBuffer` at `0x148f40` (116 bytes), from `cpsnd_e/148f40_CpExchangeTransBuffer.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpexchangetransbuffer_148f40(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    cpexchangetransbuffer_148f40_body(&mut m)
}

fn cpexchangetransbuffer_148f40_body(m: &mut Mem<'_>) {
    let mut ret: u32 = 0u32;
    m.w_u32(
        0x4c8cc0u32.wrapping_add(off!(jamloadsetcom, arg_1)),
        ((0x4c9140u32 as u32) | 0x20000000u32),
    );
    ret = {
        let __t1: u32 = 0x40000u32;
        let __t2: u32 = 0x4c8cc0u32;
        (m.call(0x148830, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
    };
    {
        let __a = 0x4b1bb8u32;
        let __v = m.r_i32(ret);
        m.w_i32(__a, __v);
    }
    if ({
        let __t3: u32 = m.r_u32(0x4c8cc0u32.wrapping_add(off!(jamloadsetcom, arg_1)));
        let __t4: u32 = (m.r_i32(0x4b1bb8u32) as u32);
        let __t5: u32 = 128u32;
        let __t6: u32 = 0u32;
        let __t7: u32 = 0u32;
        (m.call(
            0x1482b0,
            &[
                rt::sx(__t3),
                rt::sx(__t4),
                rt::sx(__t5),
                rt::sx(__t6),
                rt::sx(__t7),
            ],
            &[],
        )
        .0 as i32)
    } != 0i32)
    {
        {
            let __t8: u32 = 0x49dec0u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t8)], &[]);
            }
        };
    }
}

pub(super) fn run_148f40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cpexchangetransbuffer_148f40_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::jamloadsetcom, arg_1) == 0x8);
};

/// `CpEEInit_RpcClient` at `0x148fc0` (468 bytes), from `cpsnd_e/148fc0_CpEEInit_RpcClient.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpeeinit_rpcclient_148fc0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    cpeeinit_rpcclient_148fc0_body(&mut m)
}

fn cpeeinit_rpcclient_148fc0_body(m: &mut Mem<'_>) {
    let fp = m.enter(0x48);
    'l0: loop {
        m.step();
        'c0: {
            if ({
                let __t1: u32 = 0x4c91d0u32;
                let __t2: u32 = 0x77777777u32;
                let __t3: i32 = 0i32;
                (m.call(
                    0x112a48,
                    &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } < 0i32)
            {
                {
                    let __t4: u32 = 0x49df10u32;
                    let __t5: i32 = 0x77777777i32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t4), __t5 as i64 as u64], &[]);
                    }
                };
            }
            m.w_i32((fp + 0).wrapping_add(8 /* SEMA_PARAM::initCount */), 0i32);
            m.w_i32((fp + 0).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
            {
                let __a = 0x4b1be8u32;
                let __v = {
                    let __t6: u32 = (fp + 0);
                    (super::lcall(m, fp, 0x48, 0x10ece0, &[rt::sx(__t6)], &[]).0 as i32)
                };
                m.w_i32(__a, __v);
            }
            if (m.r_i32(0x4b1be8u32) >= 0i32) {
                let _ = {
                    let __t7: i32 = 1i32;
                    let __t8: u32 = 0x149260u32;
                    let __t9: u32 = 0x0u32;
                    (m.call(
                        0x10ea60,
                        &[__t7 as i64 as u64, rt::sx(__t8), rt::sx(__t9)],
                        &[],
                    )
                    .0 as i32)
                };
                let _ = {
                    let __t10: i32 = m.r_i32(0x4b1be8u32);
                    (m.call(0x10ed20, &[__t10 as i64 as u64], &[]).0 as i32)
                };
                let _ = {
                    let __t11: i32 = m.r_i32(0x4b1be8u32);
                    (m.call(0x10ecf0, &[__t11 as i64 as u64], &[]).0 as i32)
                };
            }
        }
        if !((m.r_u32(0x4c91d0u32.wrapping_add(0x24 /* sceSifClientData::serve */)) as u32) == 0u32)
        {
            break;
        }
    }
    'l0: loop {
        m.step();
        'c0: {
            if ({
                let __t12: u32 = 0x4c9200u32;
                let __t13: u32 = 0x77777778u32;
                let __t14: i32 = 0i32;
                (m.call(
                    0x112a48,
                    &[rt::sx(__t12), rt::sx(__t13), __t14 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } < 0i32)
            {
                {
                    let __t15: u32 = 0x49df10u32;
                    let __t16: i32 = 0x77777778i32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t15), __t16 as i64 as u64], &[]);
                    }
                };
            }
            m.w_i32(
                (fp + 0x18).wrapping_add(8 /* SEMA_PARAM::initCount */),
                0i32,
            );
            m.w_i32((fp + 0x18).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
            {
                let __a = 0x4b1be8u32;
                let __v = {
                    let __t17: u32 = (fp + 0x18);
                    (super::lcall(m, fp, 0x48, 0x10ece0, &[rt::sx(__t17)], &[]).0 as i32)
                };
                m.w_i32(__a, __v);
            }
            if (m.r_i32(0x4b1be8u32) >= 0i32) {
                let _ = {
                    let __t18: i32 = 1i32;
                    let __t19: u32 = 0x149260u32;
                    let __t20: u32 = 0x0u32;
                    (m.call(
                        0x10ea60,
                        &[__t18 as i64 as u64, rt::sx(__t19), rt::sx(__t20)],
                        &[],
                    )
                    .0 as i32)
                };
                let _ = {
                    let __t21: i32 = m.r_i32(0x4b1be8u32);
                    (m.call(0x10ed20, &[__t21 as i64 as u64], &[]).0 as i32)
                };
                let _ = {
                    let __t22: i32 = m.r_i32(0x4b1be8u32);
                    (m.call(0x10ecf0, &[__t22 as i64 as u64], &[]).0 as i32)
                };
            }
        }
        if !((m.r_u32(0x4c9200u32.wrapping_add(0x24 /* sceSifClientData::serve */)) as u32) == 0u32)
        {
            break;
        }
    }
    'l0: loop {
        m.step();
        'c0: {
            if ({
                let __t23: u32 = 0x4c9230u32;
                let __t24: u32 = 0x77777780u32;
                let __t25: i32 = 0i32;
                (m.call(
                    0x112a48,
                    &[rt::sx(__t23), rt::sx(__t24), __t25 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } < 0i32)
            {
                {
                    let __t26: u32 = 0x49df10u32;
                    let __t27: i32 = 0x77777780i32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t26), __t27 as i64 as u64], &[]);
                    }
                };
            }
            m.w_i32(
                (fp + 0x30).wrapping_add(8 /* SEMA_PARAM::initCount */),
                0i32,
            );
            m.w_i32((fp + 0x30).wrapping_add(4 /* SEMA_PARAM::maxCount */), 1i32);
            {
                let __a = 0x4b1be8u32;
                let __v = {
                    let __t28: u32 = (fp + 0x30);
                    (super::lcall(m, fp, 0x48, 0x10ece0, &[rt::sx(__t28)], &[]).0 as i32)
                };
                m.w_i32(__a, __v);
            }
            if (m.r_i32(0x4b1be8u32) >= 0i32) {
                let _ = {
                    let __t29: i32 = 1i32;
                    let __t30: u32 = 0x149260u32;
                    let __t31: u32 = 0x0u32;
                    (m.call(
                        0x10ea60,
                        &[__t29 as i64 as u64, rt::sx(__t30), rt::sx(__t31)],
                        &[],
                    )
                    .0 as i32)
                };
                let _ = {
                    let __t32: i32 = m.r_i32(0x4b1be8u32);
                    (m.call(0x10ed20, &[__t32 as i64 as u64], &[]).0 as i32)
                };
                let _ = {
                    let __t33: i32 = m.r_i32(0x4b1be8u32);
                    (m.call(0x10ecf0, &[__t33 as i64 as u64], &[]).0 as i32)
                };
            }
        }
        if !((m.r_u32(0x4c9230u32.wrapping_add(0x24 /* sceSifClientData::serve */)) as u32) == 0u32)
        {
            break;
        }
    }
    m.leave(fp);
}

pub(super) fn run_148fc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cpeeinit_rpcclient_148fc0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

/// `_CpCB_CpDelayThread` at `0x149260` (36 bytes), from `cpsnd_e/149260__CpCB_CpDelayThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - inline asm enables/disables interrupts (no effect in the port)
pub fn cpcb_cpdelaythread_149260(g: &mut dyn Guest, _arg0: i32, _arg1: u16, _arg2: u32) {
    let mut m = Mem::new(g);
    cpcb_cpdelaythread_149260_body(&mut m, _arg0, _arg1, _arg2)
}

fn cpcb_cpdelaythread_149260_body(m: &mut Mem<'_>, mut _arg0: i32, mut _arg1: u16, mut _arg2: u32) {
    let _ = {
        let __t1: i32 = m.r_i32(0x4b1be8u32);
        (m.call(0x10ed10, &[__t1 as i64 as u64], &[]).0 as i32)
    };
    cpcb_cpdelaythread_149260__eesyncei(m);
}

fn cpcb_cpdelaythread_149260__eesyncei(m: &mut Mem<'_>) {
    {
        // sync
    }
    {
        // ei
    }
}

pub(super) fn run_149260(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cpcb_cpdelaythread_149260_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as u16,
            rt_arg(int, 2) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `CpMakeSnddrvInitStr` at `0x149290` (540 bytes), from `cpsnd_e/149290_CpMakeSnddrvInitStr.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cpmakesnddrvinitstr_149290(g: &mut dyn Guest, s: u32, arg: u32) -> i8 {
    let mut m = Mem::new(g);
    cpmakesnddrvinitstr_149290_body(&mut m, s, arg)
}

fn cpmakesnddrvinitstr_149290_body(m: &mut Mem<'_>, mut s: u32, mut arg: u32) -> i8 {
    let fp = m.enter(0xa0);
    let mut p: u32 = 0u32;
    let mut ret: u8 = 0u8;
    let _ = {
        let __t1: u32 = (fp + 0);
        let __t2: u32 = 0x49df50u32;
        let __t3: i32 = m.r_i32(arg /* arg_cpdriverthread::c0e */);
        (m.call(
            0x127190,
            &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t4: u32 = (fp + 0x10);
        let __t5: u32 = 0x49df50u32;
        let __t6: i32 = m.r_i32(arg.wrapping_add(4 /* arg_cpdriverthread::c1e */));
        (m.call(
            0x127190,
            &[rt::sx(__t4), rt::sx(__t5), __t6 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t7: u32 = (fp + 0x20);
        let __t8: u32 = 0x49df50u32;
        let __t9: i32 = m.r_i32(arg.wrapping_add(8 /* arg_cpdriverthread::iflg */));
        (m.call(
            0x127190,
            &[rt::sx(__t7), rt::sx(__t8), __t9 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t10: u32 = (fp + 0x30);
        let __t11: u32 = 0x49df58u32;
        let __t12: i32 = m.r_i32(arg.wrapping_add(0xc /* arg_cpdriverthread::tspc */));
        (m.call(
            0x127190,
            &[rt::sx(__t10), rt::sx(__t11), __t12 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t13: u32 = (fp + 0x40);
        let __t14: u32 = 0x49df58u32;
        let __t15: i32 = (m.r_u16(arg.wrapping_add(0x10 /* arg_cpdriverthread::dth */)) as i32);
        (m.call(
            0x127190,
            &[rt::sx(__t13), rt::sx(__t14), __t15 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t16: u32 = (fp + 0x50);
        let __t17: u32 = 0x49df58u32;
        let __t18: i32 = (m.r_u16(arg.wrapping_add(0x12 /* arg_cpdriverthread::crth */)) as i32);
        (m.call(
            0x127190,
            &[rt::sx(__t16), rt::sx(__t17), __t18 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t19: u32 = (fp + 0x60);
        let __t20: u32 = 0x49df58u32;
        let __t21: i32 = (m.r_u16(arg.wrapping_add(0x14 /* arg_cpdriverthread::cr2th */)) as i32);
        (m.call(
            0x127190,
            &[rt::sx(__t19), rt::sx(__t20), __t21 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t22: u32 = (fp + 0x70);
        let __t23: u32 = 0x49df58u32;
        let __t24: i32 = (m.r_u16(arg.wrapping_add(0x16 /* arg_cpdriverthread::weth */)) as i32);
        (m.call(
            0x127190,
            &[rt::sx(__t22), rt::sx(__t23), __t24 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t25: u32 = (fp + 0x80);
        let __t26: u32 = 0x49df58u32;
        let __t27: i32 = (m.r_u16(arg.wrapping_add(0x18 /* arg_cpdriverthread::adsth */)) as i32);
        (m.call(
            0x127190,
            &[rt::sx(__t25), rt::sx(__t26), __t27 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t28: u32 = (fp + 0x90);
        let __t29: u32 = 0x49df58u32;
        let __t30: i32 = (m.r_u16(arg.wrapping_add(0x1a /* arg_cpdriverthread::comod */)) as i32);
        (m.call(
            0x127190,
            &[rt::sx(__t28), rt::sx(__t29), __t30 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    {
        let __a = 0x4b1be4u32;
        let __v = m.r_u16(arg.wrapping_add(0x1a /* arg_cpdriverthread::comod */));
        m.w_u16(__a, __v);
    }
    p = s;
    p = ({
        let __t33: u32 = {
            let __t31: u32 = p;
            let __t32: u32 = (fp + 0);
            (m.call(0x127870, &[rt::sx(__t31), rt::sx(__t32)], &[]).0 as u32)
        };
        let __t34: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t33), __t34 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t37: u32 = {
            let __t35: u32 = p;
            let __t36: u32 = (fp + 0x10);
            (m.call(0x127870, &[rt::sx(__t35), rt::sx(__t36)], &[]).0 as u32)
        };
        let __t38: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t37), __t38 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t41: u32 = {
            let __t39: u32 = p;
            let __t40: u32 = (fp + 0x20);
            (m.call(0x127870, &[rt::sx(__t39), rt::sx(__t40)], &[]).0 as u32)
        };
        let __t42: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t41), __t42 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t45: u32 = {
            let __t43: u32 = p;
            let __t44: u32 = (fp + 0x30);
            (m.call(0x127870, &[rt::sx(__t43), rt::sx(__t44)], &[]).0 as u32)
        };
        let __t46: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t45), __t46 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t49: u32 = {
            let __t47: u32 = p;
            let __t48: u32 = (fp + 0x40);
            (m.call(0x127870, &[rt::sx(__t47), rt::sx(__t48)], &[]).0 as u32)
        };
        let __t50: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t49), __t50 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t53: u32 = {
            let __t51: u32 = p;
            let __t52: u32 = (fp + 0x50);
            (m.call(0x127870, &[rt::sx(__t51), rt::sx(__t52)], &[]).0 as u32)
        };
        let __t54: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t53), __t54 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t57: u32 = {
            let __t55: u32 = p;
            let __t56: u32 = (fp + 0x60);
            (m.call(0x127870, &[rt::sx(__t55), rt::sx(__t56)], &[]).0 as u32)
        };
        let __t58: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t57), __t58 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t61: u32 = {
            let __t59: u32 = p;
            let __t60: u32 = (fp + 0x70);
            (m.call(0x127870, &[rt::sx(__t59), rt::sx(__t60)], &[]).0 as u32)
        };
        let __t62: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t61), __t62 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t65: u32 = {
            let __t63: u32 = p;
            let __t64: u32 = (fp + 0x80);
            (m.call(0x127870, &[rt::sx(__t63), rt::sx(__t64)], &[]).0 as u32)
        };
        let __t66: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t65), __t66 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    p = ({
        let __t69: u32 = {
            let __t67: u32 = p;
            let __t68: u32 = (fp + 0x90);
            (m.call(0x127870, &[rt::sx(__t67), rt::sx(__t68)], &[]).0 as u32)
        };
        let __t70: i32 = 0i32;
        (m.call(0x127598, &[rt::sx(__t69), __t70 as i64 as u64], &[])
            .0 as u32)
    })
    .wrapping_add(1);
    if ((((p.wrapping_sub(s) as i32 / 1) as u8) as i32) >= 251i32) {
        {
            let __t71: u32 = 0x49df60u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t71)], &[]);
            }
        };
        ret = 0u8;
    } else {
        ret = ((p.wrapping_sub(s) as i32 / 1) as u8);
    }
    {
        let __r = (ret as i8);
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_149290(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        cpmakesnddrvinitstr_149290_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as i64 as u64,
        Ps2F32::ZERO,
    )
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `cpeecomreceivethread_148070_body`: the parked call to 0x113318 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_148070_113318(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
let arg: u32 = rt_arg(int, 0) as u32;
resume_148070_113318_body(&mut Mem::with_args(g, int, float), arg);
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_148070_113318_body(m: &mut Mem<'_>, mut arg: u32) {
let _ = m.resume_call();
}

/// Resume variant of `cpeecompublishthread_1478b0_body`: the parked call to 0x10ed20 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_1478b0_10ed20(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
let arg: u32 = rt_arg(int, 0) as u32;
resume_1478b0_10ed20_body(&mut Mem::with_args(g, int, float), arg);
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_1478b0_10ed20_body(m: &mut Mem<'_>, mut arg: u32) {
#[allow(unused_assignments, unused_mut)]
let mut sifret: i32  = 0i32;
#[allow(unused_assignments, unused_mut)]
let mut rpc_command: u32  = 0u32;
#[allow(unused_assignments, unused_mut)]
let mut data: u32  = 0u32;
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();
if ((m.r_i8(0x4b1bc0u32) as i32) == (m.r_i8(0x4b1bc4u32) as i32)) {
            let _ = {
                let __t2: i32 = m.r_i32(0x4b1bd8u32);
                (m.call(0x10ed00, &[__t2 as i64 as u64], &[]).0 as i32)
            };
            continue 'l0;
        }
let _ = {
            let __t3: i32 = m.r_i32(0x4b1bdcu32);
            (m.call(0x10ec70, &[__t3 as i64 as u64], &[]).0 as i32)
        };
'l1: while ((m.r_i8(0x4b1bc0u32) as i32) != (m.r_i8(0x4b1bc4u32) as i32)) {
            m.step();
            'l2: while ({
                let __t4: u32 = 0x4c91d0u32;
                (m.call(0x112e28, &[rt::sx(__t4)], &[]).0 as i32)
            } == 1i32)
            {
                m.step();
                cpeecompublishthread_1478b0__cpdelaythread(m);
            }
            rpc_command = ({
                let __a = 0x4c9260u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(4));
                m.r_i32(__a)
            } as u32);
            data = 0x4c92e0u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(0x320));
            's2: {
                match (rpc_command & 0xffff0000u32) {
                    327680u32 => {
                        sifret = {
                            let __t5: u32 = 0x4c91d0u32;
                            let __t6: u32 = rpc_command;
                            let __t7: u32 = 0u32;
                            let __t8: u32 = data;
                            let __t9: i32 = 0i32;
                            let __t10: u32 = 0x4d2bc0u32;
                            let __t11: i32 = 0x320i32;
                            let __t12: u32 = 0x0u32;
                            let __t13: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t5),
                                    rt::sx(__t6),
                                    rt::sx(__t7),
                                    rt::sx(__t8),
                                    __t9 as i64 as u64,
                                    rt::sx(__t10),
                                    __t11 as i64 as u64,
                                    rt::sx(__t12),
                                    rt::sx(__t13),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    1245184u32 => {
                        sifret = {
                            let __t14: u32 = 0x4c91d0u32;
                            let __t15: u32 = rpc_command;
                            let __t16: u32 = 0u32;
                            let __t17: u32 = data;
                            let __t18: i32 = 0i32;
                            let __t19: u32 = 0x4d2bc0u32;
                            let __t20: i32 = 28i32;
                            let __t21: u32 = 0x0u32;
                            let __t22: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t14),
                                    rt::sx(__t15),
                                    rt::sx(__t16),
                                    rt::sx(__t17),
                                    __t18 as i64 as u64,
                                    rt::sx(__t19),
                                    __t20 as i64 as u64,
                                    rt::sx(__t21),
                                    rt::sx(__t22),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    2818048u32 | 1179648u32 | 65536u32 | 131072u32 => {
                        sifret = {
                            let __t23: u32 = 0x4c91d0u32;
                            let __t24: u32 = rpc_command;
                            let __t25: u32 = 0u32;
                            let __t26: u32 = data;
                            let __t27: i32 = 0i32;
                            let __t28: u32 = 0x4d2bc0u32;
                            let __t29: i32 = 4i32;
                            let __t30: u32 = 0x0u32;
                            let __t31: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t23),
                                    rt::sx(__t24),
                                    rt::sx(__t25),
                                    rt::sx(__t26),
                                    __t27 as i64 as u64,
                                    rt::sx(__t28),
                                    __t29 as i64 as u64,
                                    rt::sx(__t30),
                                    rt::sx(__t31),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    655360u32 => {
                        sifret = {
                            let __t32: u32 = 0x4c91d0u32;
                            let __t33: u32 = rpc_command;
                            let __t34: u32 = 0u32;
                            let __t35: u32 = data;
                            let __t36: i32 = 0x320i32;
                            let __t37: u32 = 0x4d2bc0u32;
                            let __t38: i32 = 4i32;
                            let __t39: u32 = 0x0u32;
                            let __t40: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                    rt::sx(__t34),
                                    rt::sx(__t35),
                                    __t36 as i64 as u64,
                                    rt::sx(__t37),
                                    __t38 as i64 as u64,
                                    rt::sx(__t39),
                                    rt::sx(__t40),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    2490368u32 | 2555904u32 | 2949120u32 => {
                        sifret = {
                            let __t41: u32 = 0x4c91d0u32;
                            let __t42: u32 = rpc_command;
                            let __t43: u32 = 0u32;
                            let __t44: u32 = data;
                            let __t45: i32 = 0x320i32;
                            let __t46: u32 = 0x4d2bc0u32;
                            let __t47: i32 = 4i32;
                            let __t48: u32 = 0x0u32;
                            let __t49: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t41),
                                    rt::sx(__t42),
                                    rt::sx(__t43),
                                    rt::sx(__t44),
                                    __t45 as i64 as u64,
                                    rt::sx(__t46),
                                    __t47 as i64 as u64,
                                    rt::sx(__t48),
                                    rt::sx(__t49),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    0u32 | 2621440u32 | 2686976u32 | 2752512u32 | 2883584u32 | 3014656u32
                    | 3211264u32 => {
                        sifret = {
                            let __t50: u32 = 0x4c91d0u32;
                            let __t51: u32 = rpc_command;
                            let __t52: u32 = 0u32;
                            let __t53: u32 = data;
                            let __t54: i32 = 0i32;
                            let __t55: u32 = 0x4d2bc0u32;
                            let __t56: i32 = 4i32;
                            let __t57: u32 = 0x0u32;
                            let __t58: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t50),
                                    rt::sx(__t51),
                                    rt::sx(__t52),
                                    rt::sx(__t53),
                                    __t54 as i64 as u64,
                                    rt::sx(__t55),
                                    __t56 as i64 as u64,
                                    rt::sx(__t57),
                                    rt::sx(__t58),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    3145728u32 => {
                        sifret = {
                            let __t59: u32 = 0x4c91d0u32;
                            let __t60: u32 = rpc_command;
                            let __t61: u32 = 0u32;
                            let __t62: u32 = data;
                            let __t63: i32 = 0x320i32;
                            let __t64: u32 = 0x4d2bc0u32;
                            let __t65: i32 = 4i32;
                            let __t66: u32 = 0x0u32;
                            let __t67: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t59),
                                    rt::sx(__t60),
                                    rt::sx(__t61),
                                    rt::sx(__t62),
                                    __t63 as i64 as u64,
                                    rt::sx(__t64),
                                    __t65 as i64 as u64,
                                    rt::sx(__t66),
                                    rt::sx(__t67),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    _ => {
                        sifret = {
                            let __t68: u32 = 0x4c91d0u32;
                            let __t69: u32 = rpc_command;
                            let __t70: u32 = 0u32;
                            let __t71: u32 = data;
                            let __t72: i32 = 0x320i32;
                            let __t73: u32 = 0x4d2bc0u32;
                            let __t74: i32 = 4i32;
                            let __t75: u32 = 0x0u32;
                            let __t76: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t68),
                                    rt::sx(__t69),
                                    rt::sx(__t70),
                                    rt::sx(__t71),
                                    __t72 as i64 as u64,
                                    rt::sx(__t73),
                                    __t74 as i64 as u64,
                                    rt::sx(__t75),
                                    rt::sx(__t76),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                }
            }
            if (sifret < 0i32) {
                {
                    let __t77: u32 = 0x49db40u32;
                    let __t78: i32 = sifret;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t77), __t78 as i64 as u64], &[]);
                    }
                };
            }
            let _ = {
                let __t79: u32 =
                    0x4c92e0u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(0x320));
                let __t80: i32 = 0i32;
                let __t81: u32 = 0x320u32;
                (m.call(
                    0x125d58,
                    &[rt::sx(__t79), __t80 as i64 as u64, rt::sx(__t81)],
                    &[],
                )
                .0 as u32)
            };
            {
                let __a = 0x4c9260u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(4));
                let __v = 0i32;
                m.w_i32(__a, __v);
            }
            {
                let __a = 0x4b1bc4u32;
                let __v = ((m.r_i8(0x4b1bc4u32) as i32).wrapping_add(1i32) as i8);
                m.w_i8(__a, __v);
            }
            if ((m.r_i8(0x4b1bc4u32) as i32) >= 32i32) {
                m.w_i8(0x4b1bc4u32, 0i8);
            }
            if ((m.r_i8(0x4b1bc0u32) as i32) == (m.r_i8(0x4b1bc4u32) as i32)) {
                let _ = {
                    let __t82: u32 = 0x4c91d0u32;
                    let __t83: u32 = 0xff0000u32;
                    let __t84: u32 = 0u32;
                    let __t85: u32 = data;
                    let __t86: i32 = 0i32;
                    let __t87: u32 = 0x4d2bc0u32;
                    let __t88: i32 = 4i32;
                    let __t89: u32 = 0x0u32;
                    let __t90: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t82),
                            rt::sx(__t83),
                            rt::sx(__t84),
                            rt::sx(__t85),
                            __t86 as i64 as u64,
                            rt::sx(__t87),
                            __t88 as i64 as u64,
                            rt::sx(__t89),
                            rt::sx(__t90),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                let _ = {
                    let __t91: i32 = m.r_i32(0x4b1bd8u32);
                    (m.call(0x10ed00, &[__t91 as i64 as u64], &[]).0 as i32)
                };
            }
        }
let _ = {
            let __t92: i32 = m.r_i32(0x4b1bdcu32);
            (m.call(0x10ec50, &[__t92 as i64 as u64], &[]).0 as i32)
        };
} else {
m.step();
let _ = {
            let __t1: i32 = m.r_i32(0x4b1bd4u32);
            (m.call(0x10ed20, &[__t1 as i64 as u64], &[]).0 as i32)
        };
if ((m.r_i8(0x4b1bc0u32) as i32) == (m.r_i8(0x4b1bc4u32) as i32)) {
            let _ = {
                let __t2: i32 = m.r_i32(0x4b1bd8u32);
                (m.call(0x10ed00, &[__t2 as i64 as u64], &[]).0 as i32)
            };
            continue 'l0;
        }
let _ = {
            let __t3: i32 = m.r_i32(0x4b1bdcu32);
            (m.call(0x10ec70, &[__t3 as i64 as u64], &[]).0 as i32)
        };
'l1: while ((m.r_i8(0x4b1bc0u32) as i32) != (m.r_i8(0x4b1bc4u32) as i32)) {
            m.step();
            'l2: while ({
                let __t4: u32 = 0x4c91d0u32;
                (m.call(0x112e28, &[rt::sx(__t4)], &[]).0 as i32)
            } == 1i32)
            {
                m.step();
                cpeecompublishthread_1478b0__cpdelaythread(m);
            }
            rpc_command = ({
                let __a = 0x4c9260u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(4));
                m.r_i32(__a)
            } as u32);
            data = 0x4c92e0u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(0x320));
            's2: {
                match (rpc_command & 0xffff0000u32) {
                    327680u32 => {
                        sifret = {
                            let __t5: u32 = 0x4c91d0u32;
                            let __t6: u32 = rpc_command;
                            let __t7: u32 = 0u32;
                            let __t8: u32 = data;
                            let __t9: i32 = 0i32;
                            let __t10: u32 = 0x4d2bc0u32;
                            let __t11: i32 = 0x320i32;
                            let __t12: u32 = 0x0u32;
                            let __t13: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t5),
                                    rt::sx(__t6),
                                    rt::sx(__t7),
                                    rt::sx(__t8),
                                    __t9 as i64 as u64,
                                    rt::sx(__t10),
                                    __t11 as i64 as u64,
                                    rt::sx(__t12),
                                    rt::sx(__t13),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    1245184u32 => {
                        sifret = {
                            let __t14: u32 = 0x4c91d0u32;
                            let __t15: u32 = rpc_command;
                            let __t16: u32 = 0u32;
                            let __t17: u32 = data;
                            let __t18: i32 = 0i32;
                            let __t19: u32 = 0x4d2bc0u32;
                            let __t20: i32 = 28i32;
                            let __t21: u32 = 0x0u32;
                            let __t22: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t14),
                                    rt::sx(__t15),
                                    rt::sx(__t16),
                                    rt::sx(__t17),
                                    __t18 as i64 as u64,
                                    rt::sx(__t19),
                                    __t20 as i64 as u64,
                                    rt::sx(__t21),
                                    rt::sx(__t22),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    2818048u32 | 1179648u32 | 65536u32 | 131072u32 => {
                        sifret = {
                            let __t23: u32 = 0x4c91d0u32;
                            let __t24: u32 = rpc_command;
                            let __t25: u32 = 0u32;
                            let __t26: u32 = data;
                            let __t27: i32 = 0i32;
                            let __t28: u32 = 0x4d2bc0u32;
                            let __t29: i32 = 4i32;
                            let __t30: u32 = 0x0u32;
                            let __t31: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t23),
                                    rt::sx(__t24),
                                    rt::sx(__t25),
                                    rt::sx(__t26),
                                    __t27 as i64 as u64,
                                    rt::sx(__t28),
                                    __t29 as i64 as u64,
                                    rt::sx(__t30),
                                    rt::sx(__t31),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    655360u32 => {
                        sifret = {
                            let __t32: u32 = 0x4c91d0u32;
                            let __t33: u32 = rpc_command;
                            let __t34: u32 = 0u32;
                            let __t35: u32 = data;
                            let __t36: i32 = 0x320i32;
                            let __t37: u32 = 0x4d2bc0u32;
                            let __t38: i32 = 4i32;
                            let __t39: u32 = 0x0u32;
                            let __t40: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                    rt::sx(__t34),
                                    rt::sx(__t35),
                                    __t36 as i64 as u64,
                                    rt::sx(__t37),
                                    __t38 as i64 as u64,
                                    rt::sx(__t39),
                                    rt::sx(__t40),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    2490368u32 | 2555904u32 | 2949120u32 => {
                        sifret = {
                            let __t41: u32 = 0x4c91d0u32;
                            let __t42: u32 = rpc_command;
                            let __t43: u32 = 0u32;
                            let __t44: u32 = data;
                            let __t45: i32 = 0x320i32;
                            let __t46: u32 = 0x4d2bc0u32;
                            let __t47: i32 = 4i32;
                            let __t48: u32 = 0x0u32;
                            let __t49: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t41),
                                    rt::sx(__t42),
                                    rt::sx(__t43),
                                    rt::sx(__t44),
                                    __t45 as i64 as u64,
                                    rt::sx(__t46),
                                    __t47 as i64 as u64,
                                    rt::sx(__t48),
                                    rt::sx(__t49),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    0u32 | 2621440u32 | 2686976u32 | 2752512u32 | 2883584u32 | 3014656u32
                    | 3211264u32 => {
                        sifret = {
                            let __t50: u32 = 0x4c91d0u32;
                            let __t51: u32 = rpc_command;
                            let __t52: u32 = 0u32;
                            let __t53: u32 = data;
                            let __t54: i32 = 0i32;
                            let __t55: u32 = 0x4d2bc0u32;
                            let __t56: i32 = 4i32;
                            let __t57: u32 = 0x0u32;
                            let __t58: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t50),
                                    rt::sx(__t51),
                                    rt::sx(__t52),
                                    rt::sx(__t53),
                                    __t54 as i64 as u64,
                                    rt::sx(__t55),
                                    __t56 as i64 as u64,
                                    rt::sx(__t57),
                                    rt::sx(__t58),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    3145728u32 => {
                        sifret = {
                            let __t59: u32 = 0x4c91d0u32;
                            let __t60: u32 = rpc_command;
                            let __t61: u32 = 0u32;
                            let __t62: u32 = data;
                            let __t63: i32 = 0x320i32;
                            let __t64: u32 = 0x4d2bc0u32;
                            let __t65: i32 = 4i32;
                            let __t66: u32 = 0x0u32;
                            let __t67: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t59),
                                    rt::sx(__t60),
                                    rt::sx(__t61),
                                    rt::sx(__t62),
                                    __t63 as i64 as u64,
                                    rt::sx(__t64),
                                    __t65 as i64 as u64,
                                    rt::sx(__t66),
                                    rt::sx(__t67),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    _ => {
                        sifret = {
                            let __t68: u32 = 0x4c91d0u32;
                            let __t69: u32 = rpc_command;
                            let __t70: u32 = 0u32;
                            let __t71: u32 = data;
                            let __t72: i32 = 0x320i32;
                            let __t73: u32 = 0x4d2bc0u32;
                            let __t74: i32 = 4i32;
                            let __t75: u32 = 0x0u32;
                            let __t76: u32 = 0x0u32;
                            (m.call(
                                0x112c28,
                                &[
                                    rt::sx(__t68),
                                    rt::sx(__t69),
                                    rt::sx(__t70),
                                    rt::sx(__t71),
                                    __t72 as i64 as u64,
                                    rt::sx(__t73),
                                    __t74 as i64 as u64,
                                    rt::sx(__t75),
                                    rt::sx(__t76),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                }
            }
            if (sifret < 0i32) {
                {
                    let __t77: u32 = 0x49db40u32;
                    let __t78: i32 = sifret;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t77), __t78 as i64 as u64], &[]);
                    }
                };
            }
            let _ = {
                let __t79: u32 =
                    0x4c92e0u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(0x320));
                let __t80: i32 = 0i32;
                let __t81: u32 = 0x320u32;
                (m.call(
                    0x125d58,
                    &[rt::sx(__t79), __t80 as i64 as u64, rt::sx(__t81)],
                    &[],
                )
                .0 as u32)
            };
            {
                let __a = 0x4c9260u32.wrapping_add((m.r_i8(0x4b1bc4u32) as u32).wrapping_mul(4));
                let __v = 0i32;
                m.w_i32(__a, __v);
            }
            {
                let __a = 0x4b1bc4u32;
                let __v = ((m.r_i8(0x4b1bc4u32) as i32).wrapping_add(1i32) as i8);
                m.w_i8(__a, __v);
            }
            if ((m.r_i8(0x4b1bc4u32) as i32) >= 32i32) {
                m.w_i8(0x4b1bc4u32, 0i8);
            }
            if ((m.r_i8(0x4b1bc0u32) as i32) == (m.r_i8(0x4b1bc4u32) as i32)) {
                let _ = {
                    let __t82: u32 = 0x4c91d0u32;
                    let __t83: u32 = 0xff0000u32;
                    let __t84: u32 = 0u32;
                    let __t85: u32 = data;
                    let __t86: i32 = 0i32;
                    let __t87: u32 = 0x4d2bc0u32;
                    let __t88: i32 = 4i32;
                    let __t89: u32 = 0x0u32;
                    let __t90: u32 = 0x0u32;
                    (m.call(
                        0x112c28,
                        &[
                            rt::sx(__t82),
                            rt::sx(__t83),
                            rt::sx(__t84),
                            rt::sx(__t85),
                            __t86 as i64 as u64,
                            rt::sx(__t87),
                            __t88 as i64 as u64,
                            rt::sx(__t89),
                            rt::sx(__t90),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                let _ = {
                    let __t91: i32 = m.r_i32(0x4b1bd8u32);
                    (m.call(0x10ed00, &[__t91 as i64 as u64], &[]).0 as i32)
                };
            }
        }
let _ = {
            let __t92: i32 = m.r_i32(0x4b1bdcu32);
            (m.call(0x10ec50, &[__t92 as i64 as u64], &[]).0 as i32)
        };
}
}
}
// ---- end of resume variants ----
