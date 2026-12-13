//! Draft translations of `c_pad` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classPAD::vib_reset` at `0x12d0d0` (120 bytes), from `c_pad/12d0d0_vib_reset.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn vib_reset_12d0d0(g: &mut dyn Guest, this: u32, virtual_pad_no: i32) {
    let mut m = Mem::new(g);
    vib_reset_12d0d0_body(&mut m, this, virtual_pad_no)
}

fn vib_reset_12d0d0_body(m: &mut Mem<'_>, this: u32, mut virtual_pad_no: i32) {
    let fp = m.enter(6);
    let mut idx: i32 = 0i32;
    let mut pInfo: u32 = 0u32;
    idx = m.r_i32(
        (this.wrapping_add((virtual_pad_no.wrapping_mul(60i32) as u32))).wrapping_add(0xf24),
    );
    pInfo = (this.wrapping_add((idx.wrapping_mul(0x1fci32) as u32))).wrapping_add(0x500);
    for __i in 0..6u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_u8(((fp + 0) + 0), 0u8);
    m.w_u8(((fp + 0) + 1), 0u8);
    m.w_u8(((fp + 0) + 2), 0u8);
    m.w_u8(((fp + 0) + 3), 0u8);
    m.w_u8(((fp + 0) + 4), 0u8);
    m.w_u8(((fp + 0) + 5), 0u8);
    {
        let __t1: i32 = (m.r_i32(pInfo.wrapping_add(0x14 /* PAD_INFO::m14 */))).wrapping_shr(2u32);
        let __t2: i32 = (m.r_i32(pInfo.wrapping_add(0x14 /* PAD_INFO::m14 */)) & 3i32);
        let __t3: u32 = (fp + 0);
        {
            let _ = m.call(
                0x275d48,
                &[__t1 as i64 as u64, __t2 as i64 as u64, rt::sx(__t3)],
                &[],
            );
        }
    };
    m.leave(fp);
}

pub(super) fn run_12d0d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        vib_reset_12d0d0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classPAD::pad_vib` at `0x12d650` (396 bytes), from `c_pad/pad_vib.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn pad_vib_12d650(g: &mut dyn Guest, this: u32, pPad_work: u32) {
    let mut m = Mem::new(g);
    pad_vib_12d650_body(&mut m, this, pPad_work)
}

fn pad_vib_12d650_body(m: &mut Mem<'_>, this: u32, mut pPad_work: u32) {
    let mut pVib: u32 = 0u32;
    let mut p: u32 = 0u32;
    let mut max: u16 = 0u16;
    let mut i: i32 = 0i32;
    pVib = pPad_work.wrapping_add(off!(PAD_WORK, Vib));
    if ((m.r_u32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Ability)),
    ) & 2u32)
        == 0u32)
    {
        return;
    }
    if ((m.r_u32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Input_attr)),
    ) & 2u32)
        != 0)
    {
        return;
    }
    p = pVib.wrapping_add(off!(PAD_VIB, List_small));
    m.w_u8(0x4b1b80u32, 3u8);
    max = 0u16;
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 8i32) {
            break;
        }
        if ((m.r_u8(p.wrapping_add(off!(PAD_VIB_LIST, Be_flag))) as i32) != 0i32) {
            {
                let __t1 = p.wrapping_add(off!(PAD_VIB_LIST, Timer));
                {
                    let __a = __t1;
                    let __v = ((m.r_u16(__t1) as i32).wrapping_sub(1i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            if ((m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Timer))) as i32) == 0i32) {
                m.w_u8(p.wrapping_add(off!(PAD_VIB_LIST, Be_flag)), 0u8);
            }
            {
                let __t2 = p.wrapping_add(off!(PAD_VIB_LIST, Value));
                {
                    let __a = __t2;
                    let __v = ((m.r_u16(__t2) as i32)
                        .wrapping_add((m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Add))) as i32))
                        as u16);
                    m.w_u16(__a, __v);
                }
            }
            if ((max as i32) < (m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Value))) as i32)) {
                max = m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Value)));
            }
        }
        i = i.wrapping_add(1i32);
        p = p.wrapping_add(8);
    }
    m.w_u8(0x4b1b84u32, ((max as i32).wrapping_shr(8u32) as u8));
    max = 0u16;
    p = pVib.wrapping_add(off!(PAD_VIB, List_large));
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 8i32) {
            break;
        }
        if ((m.r_u8(p.wrapping_add(off!(PAD_VIB_LIST, Be_flag))) as i32) != 0i32) {
            {
                let __t3 = p.wrapping_add(off!(PAD_VIB_LIST, Timer));
                {
                    let __a = __t3;
                    let __v = ((m.r_u16(__t3) as i32).wrapping_sub(1i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            if ((m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Timer))) as i32) == 0i32) {
                m.w_u8(p.wrapping_add(off!(PAD_VIB_LIST, Be_flag)), 0u8);
            }
            {
                let __t4 = p.wrapping_add(off!(PAD_VIB_LIST, Value));
                {
                    let __a = __t4;
                    let __v = ((m.r_u16(__t4) as i32)
                        .wrapping_add((m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Add))) as i32))
                        as u16);
                    m.w_u16(__a, __v);
                }
            }
            if ((max as i32) < (m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Value))) as i32)) {
                max = m.r_u16(p.wrapping_add(off!(PAD_VIB_LIST, Value)));
            }
        }
        i = i.wrapping_add(1i32);
        p = p.wrapping_add(8);
    }
    m.w_u8(
        0x4b1b84u32.wrapping_add(1),
        ((max as i32).wrapping_shr(8u32) as u8),
    );
    if ((m.r_i8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Virtual_pad_no)),
    ) as i32)
        != 0i32)
    {
        return;
    }
    {
        let __a = 0x4b1b98u32;
        let __v = m.r_u8(0x4b1b90u32);
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x4b1b98u32.wrapping_add(1);
        let __v = m.r_u8(0x4b1b90u32.wrapping_add(1));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x4b1b90u32;
        let __v = m.r_u8(0x4b1b84u32);
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x4b1b90u32.wrapping_add(1);
        let __v = m.r_u8(0x4b1b84u32.wrapping_add(1));
        m.w_u8(__a, __v);
    }
    if ((m.r_u8(0x4b1b98u32) as i32) != (m.r_u8(0x4b1b90u32) as i32)) {
        m.w_u8(0x4b1b84u32.wrapping_add(1), 0u8);
    }
    {
        let __a = 0x4b1b88u32;
        let __v = m.r_u8(0x4b1b84u32);
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x4b1b88u32.wrapping_add(1);
        let __v = m.r_u8(0x4b1b84u32.wrapping_add(1));
        m.w_u8(__a, __v);
    }
    {
        let __t5: i32 = (m.r_i32(
            (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Socket_no)),
        ))
        .wrapping_shr(2u32);
        let __t6: i32 = (m.r_i32(
            (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Socket_no)),
        ) & 3i32);
        let __t7: u32 = 0x4b1b88u32;
        {
            let _ = m.call(
                0x275d48,
                &[__t5 as i64 as u64, __t6 as i64 as u64, rt::sx(__t7)],
                &[],
            );
        }
    };
}

pub(super) fn run_12d650(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        pad_vib_12d650_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Ability) == 0x8);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Input_attr) == 0xc);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Socket_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Virtual_pad_no) == 0x7);
    assert!(core::mem::offset_of!(sor_types::PAD_VIB, List_large) == 0x46);
    assert!(core::mem::offset_of!(sor_types::PAD_VIB, List_small) == 0x6);
    assert!(core::mem::offset_of!(sor_types::PAD_VIB_LIST, Add) == 0x4);
    assert!(core::mem::offset_of!(sor_types::PAD_VIB_LIST, Be_flag) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PAD_VIB_LIST, Timer) == 0x6);
    assert!(core::mem::offset_of!(sor_types::PAD_VIB_LIST, Value) == 0x2);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Info) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Vib) == 0x38);
};

/// `classPAD::pad_read` at `0x12d7e0` (1368 bytes), from `c_pad/12d7e0_pad_read.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn pad_read_12d7e0(g: &mut dyn Guest, this: u32, pPad_work: u32) {
    let mut m = Mem::new(g);
    pad_read_12d7e0_body(&mut m, this, pPad_work)
}

fn pad_read_12d7e0_body(m: &mut Mem<'_>, this: u32, mut pPad_work: u32) {
    let mut socket_no: i32 = 0i32;
    let mut state: i32 = 0i32;
    let mut id0: i32 = 0i32;
    let mut id1: i32 = 0i32;
    let mut port: i32 = 0i32;
    let mut slot: i32 = 0i32;
    let mut req_state: i32 = 0i32;
    let mut cnt: i32 = 0i32;
    socket_no = m.r_i32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Socket_no)),
    );
    port = socket_no.wrapping_shr(2u32);
    slot = (socket_no & 3i32);
    state = {
        let __t1: i32 = port;
        let __t2: i32 = slot;
        (m.call(0x2756e8, &[__t1 as i64 as u64, __t2 as i64 as u64], &[])
            .0 as i32)
    };
    m.w_i32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, State)),
        state,
    );
    if ((state != 2i32) && (state != 6i32)) {
        if (state == 0i32) {
            m.w_u8(
                (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Rno)),
                0u8,
            );
        }
        {
            let __t3: u32 = this;
            let __t4: u32 = pPad_work;
            pad_read_12d7e0__pad_data_clear(m, __t3, __t4)
        };
        return;
    }
    if ({
        id0 = {
            let __t5: i32 = port;
            let __t6: i32 = slot;
            let __t7: i32 = 1i32;
            let __t8: i32 = 0i32;
            (m.call(
                0x275b58,
                &[
                    __t5 as i64 as u64,
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        let __t9: i32 = id0;
        __t9
    } != 0i32)
    {
        id1 = {
            let __t10: i32 = port;
            let __t11: i32 = slot;
            let __t12: i32 = 2i32;
            let __t13: i32 = 0i32;
            (m.call(
                0x275b58,
                &[
                    __t10 as i64 as u64,
                    __t11 as i64 as u64,
                    __t12 as i64 as u64,
                    __t13 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        if (id1 > 0i32) {
            id0 = id1;
        }
    }
    's0: {
        let __entry: usize = match (m
            .r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Rno)))
            as i32)
        {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            4i32 => 4,
            5i32 => 5,
            _ => 6,
        };
        if __entry <= 0 {
            {
                let __t14: u32 = this;
                let __t15: u32 = pPad_work;
                pad_read_12d7e0__pad_info_reset(m, __t14, __t15)
            };
            m.w_u8(
                (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                    .wrapping_add(off!(PAD_INFO, Connect)),
                1u8,
            );
        }
        if __entry <= 1 {
            if (id0 == 7i32) {
                m.w_u8(
                    (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                        .wrapping_add(off!(PAD_INFO, Rno)),
                    2u8,
                );
                {
                    let __t16: u32 = this;
                    let __t17: i32 = socket_no;
                    let __t18: u8 = 30u8;
                    let __t19: u8 = 4u8;
                    pad_read_12d7e0__pad_repeat_set(m, __t16, __t17, __t18, __t19)
                };
                {
                    let __t20: u32 = this;
                    let __t21: i32 = socket_no;
                    pad_read_12d7e0__pad_vib_init(m, __t20, __t21)
                };
            } else {
                if (id0 == 4i32) {
                    if ((m.r_u8(
                        (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                            .wrapping_add(off!(PAD_INFO, Connect)),
                    ) as i32)
                        != 0i32)
                    {
                        if (state == 6i32) {
                            cnt = {
                                let __t22: i32 = port;
                                let __t23: i32 = slot;
                                let __t24: i32 = 4i32;
                                let __t25: i32 = (-1i32);
                                (m.call(
                                    0x275b58,
                                    &[
                                        __t22 as i64 as u64,
                                        __t23 as i64 as u64,
                                        __t24 as i64 as u64,
                                        __t25 as i64 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            'l1: while ({
                                let __t26: i32 = cnt;
                                cnt = cnt.wrapping_sub(1i32);
                                __t26
                            } > 0i32)
                            {
                                m.step();
                                if ({
                                    let __t27: i32 = port;
                                    let __t28: i32 = slot;
                                    let __t29: i32 = 4i32;
                                    let __t30: i32 = cnt;
                                    (m.call(
                                        0x275b58,
                                        &[
                                            __t27 as i64 as u64,
                                            __t28 as i64 as u64,
                                            __t29 as i64 as u64,
                                            __t30 as i64 as u64,
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                } == 7i32)
                                {
                                    let _ = {
                                        let __t31: i32 = port;
                                        let __t32: i32 = slot;
                                        let __t33: i32 = cnt;
                                        let __t34: i32 = 3i32;
                                        (m.call(
                                            0x275c90,
                                            &[
                                                __t31 as i64 as u64,
                                                __t32 as i64 as u64,
                                                __t33 as i64 as u64,
                                                __t34 as i64 as u64,
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    break 'l1;
                                }
                            }
                            m.w_u8(
                                (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                    .wrapping_add(off!(PAD_INFO, Rno)),
                                5u8,
                            );
                            m.w_u8(
                                (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                    .wrapping_add(off!(PAD_INFO, Connect)),
                                1u8,
                            );
                        }
                    } else {
                        m.w_u8(
                            (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Rno)),
                            4u8,
                        );
                        {
                            let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Kind));
                            let __v = m.r_i32(0x4232c0u32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Ability));
                            let __v = (m.r_u16(0x4b0a84u32) as u32);
                            m.w_u32(__a, __v);
                        }
                    }
                } else {
                    {
                        let __t35: u32 = this;
                        let __t36: u32 = pPad_work;
                        pad_read_12d7e0__pad_data_clear(m, __t35, __t36)
                    };
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if (id0 == 4i32) {
                {
                    let __t37: u32 = this;
                    let __t38: u32 = pPad_work;
                    pad_read_12d7e0__pad_info_reset(m, __t37, __t38)
                };
            } else {
                if ({
                    let __t39: i32 = port;
                    let __t40: i32 = slot;
                    (m.call(0x275890, &[__t39 as i64 as u64, __t40 as i64 as u64], &[])
                        .0 as i32)
                } == 0i32)
                {
                    if ({
                        let __t41: i32 = port;
                        let __t42: i32 = slot;
                        (m.call(0x276048, &[__t41 as i64 as u64, __t42 as i64 as u64], &[])
                            .0 as i32)
                    } == 1i32)
                    {
                        let _ = {
                            let __t43: i32 = port;
                            let __t44: i32 = slot;
                            (m.call(0x2760a8, &[__t43 as i64 as u64, __t44 as i64 as u64], &[])
                                .0 as i32)
                        };
                        m.w_u8(
                            (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Rno)),
                            3u8,
                        );
                    } else {
                        m.w_u8(
                            (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Rno)),
                            4u8,
                        );
                        {
                            let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Kind));
                            let __v = m.r_i32(0x4232bcu32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Ability));
                            let __v = (m.r_u16(0x4b0a82u32) as u32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
            }
            break 's0;
        }
        if __entry <= 3 {
            if (id0 == 4i32) {
                {
                    let __t45: u32 = this;
                    let __t46: u32 = pPad_work;
                    pad_read_12d7e0__pad_info_reset(m, __t45, __t46)
                };
            } else {
                req_state = {
                    let __t47: i32 = port;
                    let __t48: i32 = slot;
                    (m.call(0x275890, &[__t47 as i64 as u64, __t48 as i64 as u64], &[])
                        .0 as i32)
                };
                if (req_state == 0i32) {
                    m.w_u8(
                        (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                            .wrapping_add(off!(PAD_INFO, Rno)),
                        4u8,
                    );
                    {
                        let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                            .wrapping_add(off!(PAD_INFO, Kind));
                        let __v = m.r_i32(0x4232b8u32);
                        m.w_i32(__a, __v);
                    }
                    {
                        let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                            .wrapping_add(off!(PAD_INFO, Ability));
                        let __v = (((m.r_u16(0x4b0a80u32) as i32) | (m.r_u16(0x4b0a88u32) as i32))
                            as u32);
                        m.w_u32(__a, __v);
                    }
                } else {
                    if (req_state == 1i32) {
                        m.w_u8(
                            (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Rno)),
                            4u8,
                        );
                        {
                            let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Kind));
                            let __v = m.r_i32(0x4232bcu32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                                .wrapping_add(off!(PAD_INFO, Ability));
                            let __v = (m.r_u16(0x4b0a82u32) as u32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
            }
            break 's0;
        }
        if __entry <= 4 {
            if ((m.r_u8(
                (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Id)),
            ) as i32)
                != id0)
            {
                {
                    let __t49: u32 = this;
                    let __t50: u32 = pPad_work;
                    pad_read_12d7e0__pad_info_reset(m, __t49, __t50)
                };
            } else {
                {
                    let __t51: u32 = this;
                    let __t52: u32 = pPad_work;
                    {
                        let _ = m.call(0x12d3c0, &[rt::sx(__t51), rt::sx(__t52)], &[]);
                    }
                };
                {
                    let __t53: u32 = this;
                    let __t54: u32 = pPad_work;
                    {
                        let _ = m.call(0x12d320, &[rt::sx(__t53), rt::sx(__t54)], &[]);
                    }
                };
                {
                    let __t55: u32 = this;
                    let __t56: u32 = pPad_work;
                    {
                        let _ = m.call(0x12d270, &[rt::sx(__t55), rt::sx(__t56)], &[]);
                    }
                };
            }
            break 's0;
        }
        if __entry <= 5 {
            req_state = {
                let __t57: i32 = port;
                let __t58: i32 = slot;
                (m.call(0x275890, &[__t57 as i64 as u64, __t58 as i64 as u64], &[])
                    .0 as i32)
            };
            if (req_state == 0i32) {
                m.w_u8(
                    (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                        .wrapping_add(off!(PAD_INFO, Rno)),
                    2u8,
                );
                {
                    let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                        .wrapping_add(off!(PAD_INFO, Kind));
                    let __v = m.r_i32(0x4232b8u32);
                    m.w_i32(__a, __v);
                }
                {
                    let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                        .wrapping_add(off!(PAD_INFO, Ability));
                    let __v = (m.r_u16(0x4b0a80u32) as u32);
                    m.w_u32(__a, __v);
                }
            } else {
                if (req_state == 1i32) {
                    m.w_u8(
                        (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                            .wrapping_add(off!(PAD_INFO, Rno)),
                        4u8,
                    );
                    {
                        let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                            .wrapping_add(off!(PAD_INFO, Kind));
                        let __v = m.r_i32(0x4232c0u32);
                        m.w_i32(__a, __v);
                    }
                    {
                        let __a = (pPad_work.wrapping_add(off!(PAD_WORK, Info)))
                            .wrapping_add(off!(PAD_INFO, Ability));
                        let __v = (m.r_u16(0x4b0a84u32) as u32);
                        m.w_u32(__a, __v);
                    }
                }
            }
            break 's0;
        }
    }
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Id)),
        (id0 as u8),
    );
}

fn pad_read_12d7e0__pad_vib_init(m: &mut Mem<'_>, this: u32, mut virtual_pad_no: i32) {
    let mut pVirtual: u32 = 0u32;
    let mut pad_no: i32 = 0i32;
    pVirtual = (this.wrapping_add(off!(classPAD, mPad_work_virtual)))
        .wrapping_add((virtual_pad_no as u32).wrapping_mul(0x3c));
    pad_no = (m.r_u32(pVirtual.wrapping_add(off!(VIRTUAL_PAD_WORK, Original_pad_no))) as i32);
    let _ = {
        let __t1: u32 = ((this.wrapping_add(off!(classPAD, mPad_work)))
            .wrapping_add((pad_no as u32).wrapping_mul(0x1fc)))
        .wrapping_add(off!(PAD_WORK, Vib));
        let __t2: i32 = 0i32;
        let __t3: u32 = 134u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t4: i32 = pad_no.wrapping_shr(2u32);
        let __t5: i32 = (pad_no & 3i32);
        let __t6: u32 = 0x4b0a90u32;
        (m.call(
            0x275e08,
            &[__t4 as i64 as u64, __t5 as i64 as u64, rt::sx(__t6)],
            &[],
        )
        .0 as i32)
    };
}

fn pad_read_12d7e0__pad_repeat_set(
    m: &mut Mem<'_>,
    this: u32,
    mut pad_no: i32,
    mut start: u8,
    mut next: u8,
) {
    let mut pRep: u32 = 0u32;
    pRep = ((this.wrapping_add(off!(classPAD, mPad_work)))
        .wrapping_add((pad_no as u32).wrapping_mul(0x1fc)))
    .wrapping_add(off!(PAD_WORK, Repeat));
    {
        let __a = pRep.wrapping_add(off!(PAD_REPEAT, Start));
        let __v = {
            m.w_u8(pRep.wrapping_add(off!(PAD_REPEAT, Start_old)), start);
            let __t1: u8 = m.r_u8(pRep.wrapping_add(off!(PAD_REPEAT, Start_old)));
            __t1
        };
        m.w_u8(__a, __v);
    }
    {
        let __a = pRep.wrapping_add(off!(PAD_REPEAT, Next));
        let __v = {
            m.w_u8(pRep.wrapping_add(off!(PAD_REPEAT, Next_old)), next);
            let __t2: u8 = m.r_u8(pRep.wrapping_add(off!(PAD_REPEAT, Next_old)));
            __t2
        };
        m.w_u8(__a, __v);
    }
    let _ = {
        let __t3: u32 = pRep.wrapping_add(off!(PAD_REPEAT, Timer));
        let __t4: i32 = (m.r_u8(pRep.wrapping_add(off!(PAD_REPEAT, Start))) as i32);
        let __t5: u32 = 24u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t3), __t4 as i64 as u64, rt::sx(__t5)],
            &[],
        )
        .0 as u32)
    };
}

fn pad_read_12d7e0__pad_info_reset(m: &mut Mem<'_>, this: u32, mut pPad_work: u32) {
    {
        let __t1: u32 = this;
        let __t2: u32 = pPad_work;
        pad_read_12d7e0__pad_data_clear(m, __t1, __t2)
    };
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Rno)),
        1u8,
    );
    m.w_i32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Kind)),
        0i32,
    );
    m.w_u32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Ability)),
        0u32,
    );
}

fn pad_read_12d7e0__pad_data_clear(m: &mut Mem<'_>, this: u32, mut pPad_work: u32) {
    let _ = {
        let __t1: u32 = pPad_work.wrapping_add(off!(PAD_WORK, Data));
        let __t2: i32 = 0i32;
        let __t3: u32 = 36u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t4: u32 = pPad_work.wrapping_add(off!(PAD_WORK, Custom));
        let __t5: i32 = 0i32;
        let __t6: u32 = 20u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6)],
            &[],
        )
        .0 as u32)
    };
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Rx)),
        128u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ry)),
        128u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Lx)),
        128u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ly)),
        128u8,
    );
}

pub(super) fn run_12d7e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        pad_read_12d7e0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Lx) == 0x16);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ly) == 0x17);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Rx) == 0x14);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ry) == 0x15);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Ability) == 0x8);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Connect) == 0x2);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Id) == 0x1);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Kind) == 0x10);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Rno) == 0x3);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Socket_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, State) == 0x18);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Next) == 0x1);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Next_old) == 0x3);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Start) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Start_old) == 0x2);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Timer) == 0x4);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Custom) == 0xe4);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Data) == 0xc0);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Info) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Repeat) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Vib) == 0x38);
    assert!(core::mem::offset_of!(sor_types::VIRTUAL_PAD_WORK, Original_pad_no) == 0x38);
    assert!(core::mem::offset_of!(sor_types::classPAD, mPad_work) == 0x500);
    assert!(core::mem::offset_of!(sor_types::classPAD, mPad_work_virtual) == 0xeec);
};

/// `classPAD::main` at `0x12dd40` (288 bytes), from `c_pad/12dd40_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_12dd40(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_12dd40_body(&mut m, this)
}

fn main_12dd40_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    let mut pOut: u32 = 0u32;
    let mut pW: u32 = 0u32;
    let mut pBase: u32 = 0u32;
    let mut slot: i32 = 0i32;
    let mut j: i32 = 0i32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 16i32) {
            break;
        }
        pOut = (this.wrapping_add(0xeec /* classPAD::mOut */))
            .wrapping_add((i as u32).wrapping_mul(0x3c));
        let _ = {
            let __t1: u32 = pOut /* PAD_OUT::mData */;
            let __t2: i32 = 0i32;
            let __t3: u32 = 36u32;
            (m.call(
                0x125d58,
                &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
                &[],
            )
            .0 as u32)
        };
        let _ = {
            let __t4: u32 = pOut.wrapping_add(0x24 /* PAD_OUT::mCustom */);
            let __t5: i32 = 0i32;
            let __t6: u32 = 20u32;
            (m.call(
                0x125d58,
                &[rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6)],
                &[],
            )
            .0 as u32)
        };
        m.w_u8(
            (pOut/* PAD_OUT::mData */).wrapping_add(0x14 /* PAD_DATA::mStick */),
            128u8,
        );
        m.w_u8(
            ((pOut/* PAD_OUT::mData */).wrapping_add(0x14 /* PAD_DATA::mStick */)).wrapping_add(1),
            128u8,
        );
        m.w_u8(
            ((pOut/* PAD_OUT::mData */).wrapping_add(0x14 /* PAD_DATA::mStick */)).wrapping_add(2),
            128u8,
        );
        m.w_u8(
            ((pOut/* PAD_OUT::mData */).wrapping_add(0x14 /* PAD_DATA::mStick */)).wrapping_add(3),
            128u8,
        );
        i = i.wrapping_add(1i32);
    }
    j = 0i32;
    pBase = this;
    'l0: loop {
        m.step();
        if !(j < 5i32) {
            break;
        }
        pW = pBase.wrapping_add(0x500);
        if (m.r_u8(pW /* PAD_WORK::mOpen */) != 0) {
            {
                let __t7: u32 = this;
                let __t8: u32 = pW;
                {
                    let _ = m.call(0x12d7e0, &[rt::sx(__t7), rt::sx(__t8)], &[]);
                }
            };
            {
                let __t9: u32 = this;
                let __t10: u32 = pW;
                {
                    let _ = m.call(0x12d650, &[rt::sx(__t9), rt::sx(__t10)], &[]);
                }
            };
            slot = (m.r_i8(pW.wrapping_add(7 /* PAD_WORK::mSlot */)) as i32);
            if (slot >= 0i32) {
                let _ = {
                    let __t11: u32 = (this.wrapping_add(0xeec /* classPAD::mOut */)).wrapping_add((slot as u32).wrapping_mul(0x3c)) /* PAD_OUT::mData */;
                    let __t12: u32 = pBase.wrapping_add(0x5c0);
                    let __t13: u32 = 36u32;
                    (m.call(
                        0x125ba0,
                        &[rt::sx(__t11), rt::sx(__t12), rt::sx(__t13)],
                        &[],
                    )
                    .0 as u32)
                };
                let _ = {
                    let __t14: u32 = ((this.wrapping_add(0xeec /* classPAD::mOut */))
                        .wrapping_add((slot as u32).wrapping_mul(0x3c)))
                    .wrapping_add(0x24 /* PAD_OUT::mCustom */);
                    let __t15: u32 = pBase.wrapping_add(0x5e4);
                    let __t16: u32 = 20u32;
                    (m.call(
                        0x125ba0,
                        &[rt::sx(__t14), rt::sx(__t15), rt::sx(__t16)],
                        &[],
                    )
                    .0 as u32)
                };
                m.w_i32(
                    ((this.wrapping_add(0xeec /* classPAD::mOut */))
                        .wrapping_add((slot as u32).wrapping_mul(0x3c)))
                    .wrapping_add(0x38 /* PAD_OUT::mPort */),
                    j,
                );
            }
        }
        pBase = pBase.wrapping_add(0x1fc);
        j = j.wrapping_add(1i32);
    }
}

pub(super) fn run_12dd40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_12dd40_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classPAD::open` at `0x12de60` (428 bytes), from `c_pad/12de60_open.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn open_12de60(
    g: &mut dyn Guest,
    this: u32,
    no: i32,
    virtual_pad_no: i32,
    input_attr: u32,
) -> u8 {
    let mut m = Mem::new(g);
    open_12de60_body(&mut m, this, no, virtual_pad_no, input_attr)
}

fn open_12de60_body(
    m: &mut Mem<'_>,
    this: u32,
    mut no: i32,
    mut virtual_pad_no: i32,
    mut input_attr: u32,
) -> u8 {
    let fp = m.enter(0x20);
    let mut pPad_work: u32 = 0u32;
    pPad_work = (this.wrapping_add(off!(classPAD, mPad_work)))
        .wrapping_add((no as u32).wrapping_mul(0x1fc));
    for __i in 0..32u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_i32(((fp + 0) + 0), 2i32);
    if (m.r_u8(
        ((this.wrapping_add(off!(classPAD, mPad_work)))
            .wrapping_add((no as u32).wrapping_mul(0x1fc)))
        .wrapping_add(off!(PAD_WORK, Info)), /* PAD_INFO::Open */
    ) != 0)
    {
        let _ = {
            let __t1: u32 = 0x498ad0u32;
            let __t2: i32 = no;
            (m.call(0x126f60, &[rt::sx(__t1), __t2 as i64 as u64], &[]).0 as i32)
        };
        {
            let __r = 0u8;
            m.leave(fp);
            return __r;
        }
    }
    m.w_i32(
        (fp + 0).wrapping_add(off!(scePad2SocketParam, port)),
        no.wrapping_shr(2u32),
    );
    m.w_i32(
        (fp + 0).wrapping_add(off!(scePad2SocketParam, slot)),
        (no & 3i32),
    );
    let _ = {
        let __t3: i32 = m.r_i32((fp + 0).wrapping_add(off!(scePad2SocketParam, port)));
        let __t4: i32 = m.r_i32((fp + 0).wrapping_add(off!(scePad2SocketParam, slot)));
        let __t5: u32 = (this.wrapping_add(off!(classPAD, mPad_dma_buff)))
            .wrapping_add((no as u32).wrapping_mul(0x100));
        (m.call(
            0x2752e0,
            &[__t3 as i64 as u64, __t4 as i64 as u64, rt::sx(__t5)],
            &[],
        )
        .0 as i32)
    };
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(3 /* PAD_INFO::m3 */),
        0u8,
    );
    m.w_u8(
        pPad_work.wrapping_add(off!(PAD_WORK, Info)), /* PAD_INFO::Open */
        1u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(1 /* PAD_INFO::m1 */),
        0u8,
    );
    m.w_u32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Input_attr)),
        input_attr,
    );
    m.w_i32(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(0x14 /* PAD_INFO::No */),
        no,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(4 /* PAD_INFO::m4 */),
        40u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(5 /* PAD_INFO::m5 */),
        80u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(6 /* PAD_INFO::m6 */),
        8u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Virtual_pad_no)),
        (virtual_pad_no as u8),
    );
    {
        let __t6: u32 = pPad_work.wrapping_add(off!(PAD_WORK, Data));
        let __t7: i32 = 0i32;
        let __t8: u32 = 36u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t6), __t7 as i64 as u64, rt::sx(__t8)],
                &[],
            );
        }
    };
    {
        let __t9: u32 = pPad_work.wrapping_add(off!(PAD_WORK, Custom));
        let __t10: i32 = 0i32;
        let __t11: u32 = 20u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t9), __t10 as i64 as u64, rt::sx(__t11)],
                &[],
            );
        }
    };
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Rx)),
        128u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ry)),
        128u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Lx)),
        128u8,
    );
    m.w_u8(
        (pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ly)),
        128u8,
    );
    {
        let __t12: u32 = this;
        let __t13: i32 = no;
        let __t14: u8 = 30u8;
        let __t15: u8 = 4u8;
        open_12de60__pad_repeat_set(m, __t12, __t13, __t14, __t15)
    };
    {
        let __t16: u32 = this;
        let __t17: i32 = no;
        open_12de60__pad_vib_init(m, __t16, __t17)
    };
    {
        let __r = 1u8;
        m.leave(fp);
        return __r;
    }
}

fn open_12de60__pad_vib_init(m: &mut Mem<'_>, this: u32, mut no: i32) {
    let mut pv: u32 = 0u32;
    let mut org: i32 = 0i32;
    pv = (this.wrapping_add(off!(classPAD, mPad_work_virtual)))
        .wrapping_add((no as u32).wrapping_mul(0x3c));
    org = (m.r_u32(pv.wrapping_add(off!(VIRTUAL_PAD_WORK, Original_pad_no))) as i32);
    {
        let __t1: u32 = ((this.wrapping_add(off!(classPAD, mPad_work)))
            .wrapping_add((org as u32).wrapping_mul(0x1fc)))
        .wrapping_add(off!(PAD_WORK, Vib));
        let __t2: i32 = 0i32;
        let __t3: u32 = 134u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
                &[],
            );
        }
    };
    let _ = {
        let __t4: i32 = org.wrapping_shr(2u32);
        let __t5: i32 = (org & 3i32);
        let __t6: u32 = 0x4b0a90u32;
        (m.call(
            0x275e08,
            &[__t4 as i64 as u64, __t5 as i64 as u64, rt::sx(__t6)],
            &[],
        )
        .0 as i32)
    };
}

fn open_12de60__pad_repeat_set(
    m: &mut Mem<'_>,
    this: u32,
    mut no: i32,
    mut start: u8,
    mut next: u8,
) {
    let mut pRep: u32 = 0u32;
    pRep = ((this.wrapping_add(off!(classPAD, mPad_work)))
        .wrapping_add((no as u32).wrapping_mul(0x1fc)))
    .wrapping_add(off!(PAD_WORK, Repeat));
    m.w_u8(pRep.wrapping_add(off!(PAD_REPEAT, Start_old)), start);
    m.w_u8(pRep.wrapping_add(off!(PAD_REPEAT, Start)), start);
    m.w_u8(pRep.wrapping_add(off!(PAD_REPEAT, Next_old)), next);
    m.w_u8(pRep.wrapping_add(off!(PAD_REPEAT, Next)), next);
    {
        let __t1: u32 = pRep.wrapping_add(off!(PAD_REPEAT, Timer));
        let __t2: i32 = (m.r_u8(pRep.wrapping_add(off!(PAD_REPEAT, Start))) as i32);
        let __t3: u32 = 24u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
                &[],
            );
        }
    };
}

pub(super) fn run_12de60(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        open_12de60_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
            rt_arg(int, 3) as u32,
        ) as u64,
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Lx) == 0x16);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ly) == 0x17);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Rx) == 0x14);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ry) == 0x15);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Input_attr) == 0xc);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Virtual_pad_no) == 0x7);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Next) == 0x1);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Next_old) == 0x3);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Start) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Start_old) == 0x2);
    assert!(core::mem::offset_of!(sor_types::PAD_REPEAT, Timer) == 0x4);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Custom) == 0xe4);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Data) == 0xc0);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Info) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Repeat) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Vib) == 0x38);
    assert!(core::mem::offset_of!(sor_types::VIRTUAL_PAD_WORK, Original_pad_no) == 0x38);
    assert!(core::mem::offset_of!(sor_types::classPAD, mPad_dma_buff) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classPAD, mPad_work) == 0x500);
    assert!(core::mem::offset_of!(sor_types::classPAD, mPad_work_virtual) == 0xeec);
    assert!(core::mem::offset_of!(sor_types::scePad2SocketParam, port) == 0x4);
    assert!(core::mem::offset_of!(sor_types::scePad2SocketParam, slot) == 0x8);
};

/// `classPAD::init` at `0x12e010` (208 bytes), from `c_pad/init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_12e010(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    init_12e010_body(&mut m, this)
}

fn init_12e010_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    let mut p: u32 = 0u32;
    if ({
        let __t1: i32 = 0i32;
        (m.call(0x274ed8, &[__t1 as i64 as u64], &[]).0 as i32)
    } != 1i32)
    {
        {
            let __t2: u32 = 0x498af0u32;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t2)], &[]);
            }
        };
        return;
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        {
            let __t3: u32 = (this.wrapping_add(off!(classPAD, mPad_work)))
                .wrapping_add((i as u32).wrapping_mul(0x1fc));
            let __t4: i32 = 0i32;
            let __t5: u32 = 0x1fcu32;
            {
                let _ = m.call(
                    0x125d58,
                    &[rt::sx(__t3), __t4 as i64 as u64, rt::sx(__t5)],
                    &[],
                );
            }
        };
        i = i.wrapping_add(1i32);
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 16i32) {
            break;
        }
        p = (this.wrapping_add(off!(classPAD, mPad_work_virtual)))
            .wrapping_add((i as u32).wrapping_mul(0x3c));
        {
            let __t6: u32 = p.wrapping_add(off!(VIRTUAL_PAD_WORK, Data));
            let __t7: i32 = 0i32;
            let __t8: u32 = 36u32;
            {
                let _ = m.call(
                    0x125d58,
                    &[rt::sx(__t6), __t7 as i64 as u64, rt::sx(__t8)],
                    &[],
                );
            }
        };
        {
            let __t9: u32 = p.wrapping_add(off!(VIRTUAL_PAD_WORK, Custom));
            let __t10: i32 = 0i32;
            let __t11: u32 = 20u32;
            {
                let _ = m.call(
                    0x125d58,
                    &[rt::sx(__t9), __t10 as i64 as u64, rt::sx(__t11)],
                    &[],
                );
            }
        };
        m.w_u8(
            (p.wrapping_add(off!(VIRTUAL_PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Rx)),
            128u8,
        );
        m.w_u8(
            (p.wrapping_add(off!(VIRTUAL_PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ry)),
            128u8,
        );
        m.w_u8(
            (p.wrapping_add(off!(VIRTUAL_PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Lx)),
            128u8,
        );
        m.w_u8(
            (p.wrapping_add(off!(VIRTUAL_PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ly)),
            128u8,
        );
        i = i.wrapping_add(1i32);
    }
}

pub(super) fn run_12e010(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_12e010_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Lx) == 0x16);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ly) == 0x17);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Rx) == 0x14);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ry) == 0x15);
    assert!(core::mem::offset_of!(sor_types::VIRTUAL_PAD_WORK, Custom) == 0x24);
    assert!(core::mem::offset_of!(sor_types::VIRTUAL_PAD_WORK, Data) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classPAD, mPad_work) == 0x500);
    assert!(core::mem::offset_of!(sor_types::classPAD, mPad_work_virtual) == 0xeec);
};
