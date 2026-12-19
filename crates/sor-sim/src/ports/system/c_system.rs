//! Draft translations of `c_system` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSYSTEM::draw_to_disp` at `0x1e79d0` (812 bytes), from `c_system/1e79d0_draw_to_disp.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn draw_to_disp_1e79d0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    draw_to_disp_1e79d0_body(&mut m, this)
}

fn draw_to_disp_1e79d0_body(m: &mut Mem<'_>, this: u32) {
    let mut top: u32 = 0u32;
    let mut p: u32 = 0u32;
    let mut q: u32 = 0u32;
    top = 0x4f5c00u32.wrapping_add((m.r_u8(this.wrapping_add(0xa /* classSYSTEM::m0a */)) as u32).wrapping_mul(0x280)) /* DISP_PKT::d */;
    m.w_u64(top, 0x10000013u64);
    m.w_u32(top.wrapping_add(8), 0x11000000u32);
    m.w_u32(top.wrapping_add(0xc), 0x50000013u32);
    m.w_u64(top.wrapping_add(0x10), 0x108b400000008012u64);
    m.w_u64(top.wrapping_add(0x18), 14u64);
    q = top.wrapping_add(0x20);
    if ((m.r_u8(0x551402u32) as i32) == 2i32) {
        m.w_u64(q /* QW::data */, 0x100000001ff0000u64);
    } else {
        m.w_u64(q /* QW::data */, 0xe0000001ff0000u64);
    }
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 64u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x1310000b0u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 78u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x790000007000u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 24u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x30802u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 71u64);
    q = q.wrapping_add(0x10);
    if ((m.r_u8(0x551402u32) as i32) == 2i32) {
        m.w_u64(q /* QW::data */, 0x3fc007fc00au64);
    } else {
        m.w_u64(q /* QW::data */, 0x37c007fc00au64);
    }
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 8u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x624020000u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 6u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0xff00000000080038u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 76u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x3f80000080808080u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 1u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x80008u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 3u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x79007000u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 13u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0xe092009u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 3u64);
    q = q.wrapping_add(0x10);
    if ((m.r_u8(0x551402u32) as i32) == 2i32) {
        m.w_u64(q /* QW::data */, 0x89009000u64);
        m.w_u64(q.wrapping_add(8 /* QW::reg */), 5u64);
    } else {
        m.w_u64(q /* QW::data */, 0x87009000u64);
        m.w_u64(q.wrapping_add(8 /* QW::reg */), 5u64);
    }
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x80000u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 76u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0xdf000001ff0000u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 64u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x310000b0u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 78u64);
    q = q.wrapping_add(0x10);
    {
        let __a = q /* QW::data */;
        let __v = {
            let __a = (m.r_u32(0x4ec27cu32)).wrapping_add(0x40);
            m.r_u64(__a)
        };
        m.w_u64(__a, __v);
    }
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 24u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0x517fdu64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 71u64);
    q = q.wrapping_add(0x10);
    m.w_u64(q /* QW::data */, 0u64);
    m.w_u64(q.wrapping_add(8 /* QW::reg */), 8u64);
    q = q.wrapping_add(0x10);
    p = q;
    m.w_u64(p, 0x70000000u64);
    m.w_u32(p.wrapping_add(8), 0u32);
    m.w_u32(p.wrapping_add(0xc), 0u32);
    {
        let __t1: i32 = 0i32;
        {
            let _ = m.call(0x10ef60, &[__t1 as i64 as u64], &[]);
        }
    };
    {
        let __t2: i32 = 0i32;
        let __t3: i32 = 0i32;
        {
            let _ = m.call(0x1011c8, &[__t2 as i64 as u64, __t3 as i64 as u64], &[]);
        }
    };
    m.w_u32(0x1000a020u32, 0u32);
    m.w_u32(0x1000a030u32, (top as u32));
    m.w_u32(0x1000a000u32, 5u32);
    m.w_u32(0x1000a000u32, 0x105u32);
}

pub(super) fn run_1e79d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        draw_to_disp_1e79d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `ClearVRAM` at `0x1e7d00` (508 bytes), from `c_system/1e7d00_ClearVRAM.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn clearvram_1e7d00(g: &mut dyn Guest, r: u8, g_: u8, b: u8, a: u8) {
    let mut m = Mem::new(g);
    clearvram_1e7d00_body(&mut m, r, g_, b, a)
}

fn clearvram_1e7d00_body(m: &mut Mem<'_>, mut r: u8, mut g_: u8, mut b: u8, mut a: u8) {
    let fp = m.enter(0xc);
    {
        let __t1: u32 = (fp + 0);
        let __t2: u32 = (((0x4f5b00u32 as u32) | 0x20000000u32) as u32);
        {
            let _ = m.call(0x1025f8, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
    {
        let __t3: u32 = (fp + 0);
        {
            let _ = m.call(0x102608, &[rt::sx(__t3)], &[]);
        }
    };
    {
        let __t4: u32 = (fp + 0);
        let __t5: u64 = 0x100000000000800au64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t4), __t5 as u64], &[]);
        }
    };
    {
        let __t6: u32 = (fp + 0);
        let __t7: u64 = 14u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t6), __t7 as u64], &[]);
        }
    };
    {
        let __t8: u32 = (fp + 0);
        let __t9: u64 = 1u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t8), __t9 as u64], &[]);
        }
    };
    {
        let __t10: u32 = (fp + 0);
        let __t11: u64 = 26u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t10), __t11 as u64], &[]);
        }
    };
    {
        let __t12: u32 = (fp + 0);
        let __t13: u64 = 0x100000u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t12), __t13 as u64], &[]);
        }
    };
    {
        let __t14: u32 = (fp + 0);
        let __t15: u64 = 76u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t14), __t15 as u64], &[]);
        }
    };
    {
        let __t16: u32 = (fp + 0);
        let __t17: u64 = 0x1310000b0u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t16), __t17 as u64], &[]);
        }
    };
    {
        let __t18: u32 = (fp + 0);
        let __t19: u64 = 78u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t18), __t19 as u64], &[]);
        }
    };
    {
        let __t20: u32 = (fp + 0);
        let __t21: u64 = 0u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t20), __t21 as u64], &[]);
        }
    };
    {
        let __t22: u32 = (fp + 0);
        let __t23: u64 = 24u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t22), __t23 as u64], &[]);
        }
    };
    {
        let __t24: u32 = (fp + 0);
        let __t25: u64 = 0x400000004000000u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t24), __t25 as u64], &[]);
        }
    };
    {
        let __t26: u32 = (fp + 0);
        let __t27: u64 = 64u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t26), __t27 as u64], &[]);
        }
    };
    {
        let __t28: u32 = (fp + 0);
        let __t29: u64 = 0x30000u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t28), __t29 as u64], &[]);
        }
    };
    {
        let __t30: u32 = (fp + 0);
        let __t31: u64 = 71u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t30), __t31 as u64], &[]);
        }
    };
    {
        let __t32: u32 = (fp + 0);
        let __t33: u64 = 6u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t32), __t33 as u64], &[]);
        }
    };
    {
        let __t34: u32 = (fp + 0);
        let __t35: u64 = 0u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t34), __t35 as u64], &[]);
        }
    };
    {
        let __t36: u32 = (fp + 0);
        let __t37: u64 = (((((r as u64) | (g_ as u64).wrapping_shl(8u32))
            | (b as u64).wrapping_shl(16u32))
            | (a as u64).wrapping_shl(24u32))
            | 0x3f80000000000000u64);
        {
            let _ = m.call(0x102688, &[rt::sx(__t36), __t37 as u64], &[]);
        }
    };
    {
        let __t38: u32 = (fp + 0);
        let __t39: u64 = 1u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t38), __t39 as u64], &[]);
        }
    };
    {
        let __t40: u32 = (fp + 0);
        let __t41: u64 = 0u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t40), __t41 as u64], &[]);
        }
    };
    {
        let __t42: u32 = (fp + 0);
        let __t43: u64 = 4u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t42), __t43 as u64], &[]);
        }
    };
    {
        let __t44: u32 = (fp + 0);
        let __t45: u64 = 0x40004000u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t44), __t45 as u64], &[]);
        }
    };
    {
        let __t46: u32 = (fp + 0);
        let __t47: u64 = 4u64;
        {
            let _ = m.call(0x102688, &[rt::sx(__t46), __t47 as u64], &[]);
        }
    };
    {
        let __t48: u32 = (fp + 0);
        {
            let _ = m.call(0x102618, &[rt::sx(__t48)], &[]);
        }
    };
    {
        let __t49: u32 = 0x1000a000u32;
        let __t50: u32 = (((m.r_u32((fp + 0).wrapping_add(off!(sceGifPacket, pBase))) as u32)
            & 0xfffffffu32) as u32);
        let __t52: i32 = {
            let __t51: u32 = (fp + 0);
            (m.call(0x102670, &[rt::sx(__t51)], &[]).0 as i32)
        };
        {
            let _ = m.call(
                0x1022a0,
                &[rt::sx(__t49), rt::sx(__t50), __t52 as i64 as u64],
                &[],
            );
        }
    };
    let _ = {
        let __t53: i32 = 0i32;
        let __t54: i32 = 0i32;
        (m.call(0x1011c8, &[__t53 as i64 as u64, __t54 as i64 as u64], &[])
            .0 as i32)
    };
    m.leave(fp);
}

pub(super) fn run_1e7d00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        clearvram_1e7d00_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u8,
            rt_arg(int, 1) as u8,
            rt_arg(int, 2) as u8,
            rt_arg(int, 3) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::sceGifPacket, pBase) == 0x4);
};

/// `classSYSTEM::change_display_mode` at `0x1e8750` (1004 bytes), from `c_system/1e8750_change_display_mode.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn change_display_mode_1e8750(g: &mut dyn Guest, this: u32, mode: i32) {
    let mut m = Mem::new(g);
    change_display_mode_1e8750_body(&mut m, this, mode)
}

fn change_display_mode_1e8750_body(m: &mut Mem<'_>, this: u32, mut mode: i32) {
    let mut i: i32 = 0i32;
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) | 0x8000000u32);
        m.w_u32(__a, __v);
    }
    let _ = {
        let __t1: u32 = 0x0u32;
        (m.call(0x101848, &[rt::sx(__t1)], &[]).0 as i32)
    };
    let _ = {
        let __t2: i32 = 0i32;
        (m.call(0x10f7c0, &[__t2 as i64 as u64], &[]).0 as i32)
    };
    let _ = {
        let __t3: i32 = 0i32;
        (m.call(0x101130, &[__t3 as i64 as u64], &[]).0 as i32)
    };
    'l0: while ({
        let __t4: i32 = 0i32;
        (m.call(0x101130, &[__t4 as i64 as u64], &[]).0 as i32)
    } == 0i32)
    {
        m.step();
    }
    if (mode == 2i32) {
        let _ = {
            let __t5: i16 = 0i16;
            let __t6: i16 = 1i16;
            let __t7: i16 = 3i16;
            let __t8: i16 = 1i16;
            (m.call(
                0x1003c8,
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
    } else {
        let _ = {
            let __t9: i16 = 0i16;
            let __t10: i16 = 1i16;
            let __t11: i16 = 2i16;
            let __t12: i16 = 1i16;
            (m.call(
                0x1003c8,
                &[
                    __t9 as i64 as u64,
                    __t10 as i64 as u64,
                    __t11 as i64 as u64,
                    __t12 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 20i32) {
            break;
        }
        let _ = {
            let __t13: i32 = 0i32;
            (m.call(0x101130, &[__t13 as i64 as u64], &[]).0 as i32)
        };
        i = i.wrapping_add(1i32);
    }
    {
        let __t14: u32 = this;
        {
            let _ = m.call(0x1e8c20, &[rt::sx(__t14)], &[]);
        }
    };
    let _ = {
        let __t15: u32 = 0x1e8f50u32;
        (m.call(0x101848, &[rt::sx(__t15)], &[]).0 as i32)
    };
    if (mode == 2i32) {
        {
            let __t16: u32 = this;
            let __t17: i16 = 0x100i16;
            change_display_mode_1e8750__disp_set(m, __t16, __t17)
        };
    } else {
        {
            let __t18: u32 = this;
            let __t19: i16 = 224i16;
            change_display_mode_1e8750__disp_set(m, __t18, __t19)
        };
    }
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xf7ffffffu32);
        m.w_u32(__a, __v);
    }
}

fn change_display_mode_1e8750__disp_set(m: &mut Mem<'_>, mut pSys: u32, mut h: i16) {
    let fp = m.enter(0x330);
    let mut dx: i32 = 0i32;
    let mut dy: i32 = 0i32;
    {
        let __t1: u32 = (fp + 0);
        let __t2: i16 = 0i16;
        let __t3: i16 = 0x200i16;
        let __t4: i16 = h;
        let __t5: i16 = 2i16;
        let __t6: i16 = 49i16;
        let __t7: i16 = 1i16;
        {
            let _ = m.call(
                0x101ac8,
                &[
                    rt::sx(__t1),
                    __t2 as i64 as u64,
                    __t3 as i64 as u64,
                    __t4 as i64 as u64,
                    __t5 as i64 as u64,
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                ],
                &[],
            );
        }
    };
    let _ = {
        let __t8: u32 = pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */);
        let __t9: u32 = (fp + 0).wrapping_add(off!(sceGsDBuffDc, disp));
        let __t10: u32 = 40u32;
        (m.call(0x125ba0, &[rt::sx(__t8), rt::sx(__t9), rt::sx(__t10)], &[])
            .0 as u32)
    };
    let _ = {
        let __t11: u32 = (pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38);
        let __t12: u32 = ((fp + 0).wrapping_add(off!(sceGsDBuffDc, disp))).wrapping_add(0x28);
        let __t13: u32 = 40u32;
        (m.call(
            0x125ba0,
            &[rt::sx(__t11), rt::sx(__t12), rt::sx(__t13)],
            &[],
        )
        .0 as u32)
    };
    {
        let __a = (pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN1 */;
        let __v = ({
            {
                let __a = ((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN1 */;
                let __v = (1u64 as u64);
                let __a = __a.wrapping_add(0);
                let __o = m.r_u8(__a);
                m.w_u8(__a, (__o & !(0x1u8 << 0)) | (((__v as u8) & 0x1u8) << 0));
            }
            let __t14: u64 = ((m.r_u64(((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN1 */) >> 0) & 0x1u64);
            __t14
        } as u64);
        let __a = __a.wrapping_add(0);
        let __o = m.r_u8(__a);
        m.w_u8(__a, (__o & !(0x1u8 << 0)) | (((__v as u8) & 0x1u8) << 0));
    }
    {
        let __a = (pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN2 */;
        let __v = ({
            {
                let __a = ((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN2 */;
                let __v = (0u64 as u64);
                let __a = __a.wrapping_add(0);
                let __o = m.r_u8(__a);
                m.w_u8(__a, (__o & !(0x1u8 << 1)) | (((__v as u8) & 0x1u8) << 1));
            }
            let __t15: u64 = ((m.r_u64(((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN2 */) >> 1) & 0x1u64);
            __t15
        } as u64);
        let __a = __a.wrapping_add(0);
        let __o = m.r_u8(__a);
        m.w_u8(__a, (__o & !(0x1u8 << 1)) | (((__v as u8) & 0x1u8) << 1));
    }
    {
        let __a = (pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::ALP */;
        let __v = ({
            {
                let __a = ((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::ALP */;
                let __v = (255u64 as u64);
                let __a = __a.wrapping_add(1);
                let __o = m.r_u8(__a);
                m.w_u8(__a, (__o & !(0xffu8 << 0)) | (((__v as u8) & 0xffu8) << 0));
            }
            let __t16: u64 = ((m.r_u64(((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::ALP */) >> 8) & 0xffu64);
            __t16
        } as u64);
        let __a = __a.wrapping_add(1);
        let __o = m.r_u8(__a);
        m.w_u8(__a, (__o & !(0xffu8 << 0)) | (((__v as u8) & 0xffu8) << 0));
    }
    dy = (m.r_i8(0x551406u32) as i32);
    dx = (m.r_i8(0x551405u32) as i32);
    if ((m.r_u8(0x551402u32) as i32) == 2i32) {
        {
            let __a = ((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */))
                .wrapping_add(0x28 /* WBUF_DISP::pad */))
            .wrapping_add(8);
            let __v = {
                m.w_u64(
                    (((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38))
                        .wrapping_add(0x28 /* WBUF_DISP::pad */))
                    .wrapping_add(8),
                    (((((((dx.wrapping_mul(5i32)).wrapping_add(0x27ci32) as u64)
                        | (dy.wrapping_add(72i32) as u64).wrapping_shl(12u32))
                        | 0x2000000u64)
                        | 0u64)
                        | 0x9ff00000000u64)
                        | 0x1fd00000000000u64),
                );
                let __t17: u64 = m.r_u64(
                    (((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38))
                        .wrapping_add(0x28 /* WBUF_DISP::pad */))
                    .wrapping_add(8),
                );
                __t17
            };
            m.w_u64(__a, __v);
        }
    } else {
        {
            let __a = ((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */))
                .wrapping_add(0x28 /* WBUF_DISP::pad */))
            .wrapping_add(8);
            let __v = {
                m.w_u64(
                    (((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38))
                        .wrapping_add(0x28 /* WBUF_DISP::pad */))
                    .wrapping_add(8),
                    (((((((dx.wrapping_mul(5i32)).wrapping_add(0x27ci32) as u64)
                        | (dy.wrapping_add(50i32) as u64).wrapping_shl(12u32))
                        | 0x2000000u64)
                        | 0u64)
                        | 0x9ff00000000u64)
                        | 0x1bf00000000000u64),
                );
                let __t18: u64 = m.r_u64(
                    (((pSys.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38))
                        .wrapping_add(0x28 /* WBUF_DISP::pad */))
                    .wrapping_add(8),
                );
                __t18
            };
            m.w_u64(__a, __v);
        }
    }
    m.leave(fp);
}

pub(super) fn run_1e8750(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        change_display_mode_1e8750_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::sceGsDBuffDc, disp) == 0x0);
    assert!(core::mem::offset_of!(sor_types::sceGsDispEnv, pmode) == 0x0);
};

/// `classSYSTEM::init_gs_reg` at `0x1e8c20` (624 bytes), from `c_system/1e8c20_init_gs_reg.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_gs_reg_1e8c20(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    init_gs_reg_1e8c20_body(&mut m, this)
}

fn init_gs_reg_1e8c20_body(m: &mut Mem<'_>, this: u32) {
    let mut pA: u32 = 0u32;
    pA = this.wrapping_add(0x2150 /* classSYSTEM::mGsInitA */);
    m.w_u64(
        pA, /* GS_INIT_PKT_A::h */
        /* GS_INIT_PKT::dmatag */
        0x70000010u64,
    );
    m.w_u32(
        (pA/* GS_INIT_PKT_A::h */).wrapping_add(8 /* GS_INIT_PKT::vif0 */),
        0u32,
    );
    m.w_u32(
        ((pA/* GS_INIT_PKT_A::h */).wrapping_add(0x10 /* __anon_rec1::giftag32 */)).wrapping_add(4),
        0u32,
    );
    m.w_u64(
        (pA/* GS_INIT_PKT_A::h */).wrapping_add(0x10 /* __anon_rec1::giftag */),
        0x100000000000800fu64,
    );
    m.w_u64(
        ((pA/* GS_INIT_PKT_A::h */).wrapping_add(0x10 /* __anon_rec1::giftag */)).wrapping_add(8),
        14u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(8),
        69u64,
    );
    m.w_u64(pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */), 0u64);
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x10)).wrapping_add(8),
        34u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x10),
        1u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x20)).wrapping_add(8),
        26u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x20),
        1u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x30)).wrapping_add(8),
        70u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x30),
        1u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x40)).wrapping_add(8),
        73u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x40),
        0u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x50)).wrapping_add(8),
        64u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x50),
        0xdf000001ff0000u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x60)).wrapping_add(8),
        74u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x60),
        0u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x70)).wrapping_add(8),
        71u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x70),
        0x517fdu64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x80)).wrapping_add(8),
        20u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x80),
        97u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x90)).wrapping_add(8),
        78u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0x90),
        0x310000b0u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xa0)).wrapping_add(8),
        65u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xa0),
        0xdf000001ff0000u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xb0)).wrapping_add(8),
        75u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xb0),
        0u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xc0)).wrapping_add(8),
        72u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xc0),
        0x5020bu64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xd0)).wrapping_add(8),
        21u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xd0),
        97u64,
    );
    m.w_u64(
        ((pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xe0)).wrapping_add(8),
        79u64,
    );
    m.w_u64(
        (pA.wrapping_add(0x20 /* GS_INIT_PKT_A::ad */)).wrapping_add(0xe0),
        0x310000b0u64,
    );
    {
        let __t1: i32 = 0i32;
        {
            let _ = m.call(0x10ef60, &[__t1 as i64 as u64], &[]);
        }
    };
    {
        let __t2: i32 = 0i32;
        let __t3: i32 = 0i32;
        {
            let _ = m.call(0x1011c8, &[__t2 as i64 as u64, __t3 as i64 as u64], &[]);
        }
    };
    m.w_u32(0x1000a020u32, 0u32);
    m.w_u32(0x1000a030u32, (pA as u32));
    m.w_u32(0x1000a000u32, 0x105u32);
    m.w_u64(this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */) /* GS_INIT_PKT_B::h */ /* GS_INIT_PKT::dmatag */, 0x7000000fu64);
    m.w_u32(
        (this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */)/* GS_INIT_PKT_B::h */)
            .wrapping_add(8 /* GS_INIT_PKT::vif0 */),
        0u32,
    );
    m.w_u32(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */)/* GS_INIT_PKT_B::h */)
            .wrapping_add(0x10 /* __anon_rec1::giftag32 */))
        .wrapping_add(4),
        0u32,
    );
    m.w_u64(
        (this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */)/* GS_INIT_PKT_B::h */)
            .wrapping_add(0x10 /* __anon_rec1::giftag */),
        0x100000000000800eu64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */)/* GS_INIT_PKT_B::h */)
            .wrapping_add(0x10 /* __anon_rec1::giftag */))
        .wrapping_add(8),
        14u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(8),
        76u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x10))
        .wrapping_add(8),
        77u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x20))
        .wrapping_add(8),
        24u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x30))
        .wrapping_add(8),
        25u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x40))
        .wrapping_add(8),
        71u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x40),
        0x517fdu64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x50))
        .wrapping_add(8),
        72u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x50),
        0x5020bu64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x60))
        .wrapping_add(8),
        20u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x60),
        97u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x70))
        .wrapping_add(8),
        21u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x70),
        97u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x80))
        .wrapping_add(8),
        78u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x80),
        0x310000b0u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x90))
        .wrapping_add(8),
        79u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0x90),
        0x310000b0u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xa0))
        .wrapping_add(8),
        64u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xa0),
        0xdf000001ff0000u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xb0))
        .wrapping_add(8),
        65u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xb0),
        0xdf000001ff0000u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xc0))
        .wrapping_add(8),
        8u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xc0),
        0u64,
    );
    m.w_u64(
        (((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xd0))
        .wrapping_add(8),
        9u64,
    );
    m.w_u64(
        ((this.wrapping_add(0x2260 /* classSYSTEM::mGsInitB */))
            .wrapping_add(0x20 /* GS_INIT_PKT_B::ad */))
        .wrapping_add(0xd0),
        0u64,
    );
    m.w_u64(0x12000020u32, 3u64);
    m.w_u64(0x120000e0u32, 0u64);
}

pub(super) fn run_1e8c20(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_gs_reg_1e8c20_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classSYSTEM::vsync_callback` at `0x1e8f50` (100 bytes), from `c_system/1e8f50_vsync_callback.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - inline asm enables/disables interrupts (no effect in the port)
pub fn vsync_callback_1e8f50(g: &mut dyn Guest, _arg0: i32) -> i32 {
    let mut m = Mem::new(g);
    vsync_callback_1e8f50_body(&mut m, _arg0)
}

fn vsync_callback_1e8f50_body(m: &mut Mem<'_>, mut _arg0: i32) -> i32 {
    if (m.r_u8(0x4ea140u32.wrapping_add(9 /* classSYSTEM::mDispReq */)) != 0) {
        m.w_u8(0x4ea140u32.wrapping_add(9 /* classSYSTEM::mDispReq */), 0u8);
        m.w_u64(0x12000070u32, 0x1038u64);
        m.w_u64(0x12000090u32, 0x1038u64);
    }
    {
        let _ = m.call(0x281e30, &[], &[]);
    };
    {
        let __t1 = 0x4ea140u32 /* classSYSTEM::mVsyncCount */;
        {
            let __a = __t1;
            let __v = (m.r_i32(__t1)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
    }
    vsync_callback_1e8f50__eesyncei(m);
    return 0i32;
}

fn vsync_callback_1e8f50__eesyncei(m: &mut Mem<'_>) {
    {
        // sync
    }
    {
        // ei
    }
}

pub(super) fn run_1e8f50(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            vsync_callback_1e8f50_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as i32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}

/// `classSYSTEM::wbuf_make_init_tag` at `0x1e8fc0` (780 bytes), from `c_system/1e8fc0_wbuf_make_init_tag.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn wbuf_make_init_tag_1e8fc0(
    g: &mut dyn Guest,
    this: u32,
    psm: i16,
    w: i16,
    h: i16,
    ztest: i16,
    zpsm: i16,
    clear: i16,
) {
    let mut m = Mem::new(g);
    wbuf_make_init_tag_1e8fc0_body(&mut m, this, psm, w, h, ztest, zpsm, clear)
}

fn wbuf_make_init_tag_1e8fc0_body(
    m: &mut Mem<'_>,
    this: u32,
    mut psm: i16,
    mut w: i16,
    mut h: i16,
    mut ztest: i16,
    mut zpsm: i16,
    mut clear: i16,
) {
    let fp = m.enter(0x330);
    let mut i: i32 = 0i32;
    {
        let __t1: u32 = (fp + 0);
        let __t2: i16 = psm;
        let __t3: i16 = w;
        let __t4: i16 = h;
        let __t5: i16 = ztest;
        let __t6: i16 = zpsm;
        let __t7: i16 = clear;
        {
            let _ = m.call(
                0x101ac8,
                &[
                    rt::sx(__t1),
                    __t2 as i64 as u64,
                    __t3 as i64 as u64,
                    __t4 as i64 as u64,
                    __t5 as i64 as u64,
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                ],
                &[],
            );
        }
    };
    let _ = {
        let __t8: u32 = this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */) /* WBUF_DISP::disp */;
        let __t9: u32 = (fp + 0).wrapping_add(off!(sceGsDBuffDc, disp));
        let __t10: u32 = 0x28u32;
        (m.call(0x125ba0, &[rt::sx(__t8), rt::sx(__t9), rt::sx(__t10)], &[])
            .0 as u32)
    };
    let _ = {
        let __t11: u32 = (this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */;
        let __t12: u32 = ((fp + 0).wrapping_add(off!(sceGsDBuffDc, disp))).wrapping_add(0x28);
        let __t13: u32 = 0x28u32;
        (m.call(
            0x125ba0,
            &[rt::sx(__t11), rt::sx(__t12), rt::sx(__t13)],
            &[],
        )
        .0 as u32)
    };
    {
        let __a = (this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN1 */;
        let __v = ({
            {
                let __a = ((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN1 */;
                let __v = (1u64 as u64);
                let __a = __a.wrapping_add(0);
                let __o = m.r_u8(__a);
                m.w_u8(__a, (__o & !(0x1u8 << 0)) | (((__v as u8) & 0x1u8) << 0));
            }
            let __t14: u64 = ((m.r_u64(((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN1 */) >> 0) & 0x1u64);
            __t14
        } as u64);
        let __a = __a.wrapping_add(0);
        let __o = m.r_u8(__a);
        m.w_u8(__a, (__o & !(0x1u8 << 0)) | (((__v as u8) & 0x1u8) << 0));
    }
    {
        let __a = (this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN2 */;
        let __v = ({
            {
                let __a = ((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN2 */;
                let __v = (0u64 as u64);
                let __a = __a.wrapping_add(0);
                let __o = m.r_u8(__a);
                m.w_u8(__a, (__o & !(0x1u8 << 1)) | (((__v as u8) & 0x1u8) << 1));
            }
            let __t15: u64 = ((m.r_u64(((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::EN2 */) >> 1) & 0x1u64);
            __t15
        } as u64);
        let __a = __a.wrapping_add(0);
        let __o = m.r_u8(__a);
        m.w_u8(__a, (__o & !(0x1u8 << 1)) | (((__v as u8) & 0x1u8) << 1));
    }
    {
        let __a = (this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::ALP */;
        let __v = ({
            {
                let __a = ((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::ALP */;
                let __v = (255u64 as u64);
                let __a = __a.wrapping_add(1);
                let __o = m.r_u8(__a);
                m.w_u8(__a, (__o & !(0xffu8 << 0)) | (((__v as u8) & 0xffu8) << 0));
            }
            let __t16: u64 = ((m.r_u64(((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(0x38) /* WBUF_DISP::disp */).wrapping_add(off!(sceGsDispEnv, pmode)) /* sceGsPmode::ALP */) >> 8) & 0xffu64);
            __t16
        } as u64);
        let __a = __a.wrapping_add(1);
        let __o = m.r_u8(__a);
        m.w_u8(__a, (__o & !(0xffu8 << 0)) | (((__v as u8) & 0xffu8) << 0));
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 2i32) {
            break;
        }
        m.w_u64(
            (this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)), /* WBUF_DRAW_PKT::dmatag */
            0x1000000eu64,
        );
        m.w_u32(
            ((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(8 /* WBUF_DRAW_PKT::vif0 */),
            0u32,
        );
        m.w_u32(
            ((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0xc /* WBUF_DRAW_PKT::vif1 */),
            0x5000000eu32,
        );
        m.w_u64(
            ((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0xf0 /* WBUF_DRAW_PKT::endtag */),
            0x70000000u64,
        );
        m.w_u32(
            ((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0xf8 /* WBUF_DRAW_PKT::end0 */),
            0u32,
        );
        m.w_u32(
            ((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0xfc /* WBUF_DRAW_PKT::end1 */),
            0u32,
        );
        m.w_u64(
            ((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x10 /* WBUF_DRAW_PKT::giftag */),
            0x100000000000800du64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x10 /* WBUF_DRAW_PKT::giftag */))
            .wrapping_add(8),
            14u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(8),
            76u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x10))
            .wrapping_add(8),
            77u64,
        );
        m.w_u64(
            ((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */),
            0x80000u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x10),
            0x80000u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x20))
            .wrapping_add(8),
            24u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x30))
            .wrapping_add(8),
            25u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x40))
            .wrapping_add(8),
            71u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x40),
            0x30000u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x50))
            .wrapping_add(8),
            0u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x50),
            6u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x60))
            .wrapping_add(8),
            1u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x60),
            0x100000000u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x70))
            .wrapping_add(8),
            13u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x70),
            0x79007000u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x80))
            .wrapping_add(8),
            5u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x80),
            0x87009000u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x90))
            .wrapping_add(8),
            71u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0x90),
            0x517fdu64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0xa0))
            .wrapping_add(8),
            8u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0xa0),
            0u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0xb0))
            .wrapping_add(8),
            9u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0xb0),
            0u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                .wrapping_add((i as u32).wrapping_mul(0x100)))
            .wrapping_add(0x20 /* WBUF_DRAW_PKT::ad */))
            .wrapping_add(0xc0))
            .wrapping_add(8),
            63u64,
        );
        i = i.wrapping_add(1i32);
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 2i32) {
            break;
        }
        m.w_u64(
            (this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)), /* WBUF_CLEAR_PKT::dmatag */
            0x10000009u64,
        );
        m.w_u32(
            ((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(8 /* WBUF_CLEAR_PKT::vif0 */),
            0u32,
        );
        m.w_u32(
            ((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0xc /* WBUF_CLEAR_PKT::vif1 */),
            0x50000009u32,
        );
        m.w_u64(
            ((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0xa0 /* WBUF_CLEAR_PKT::endtag */),
            0x70000000u64,
        );
        m.w_u32(
            ((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0xa8 /* WBUF_CLEAR_PKT::end0 */),
            0u32,
        );
        m.w_u32(
            ((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0xac /* WBUF_CLEAR_PKT::end1 */),
            0u32,
        );
        m.w_u64(
            ((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x10 /* WBUF_CLEAR_PKT::giftag */),
            0x1000000000008008u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x10 /* WBUF_CLEAR_PKT::giftag */))
            .wrapping_add(8),
            14u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(8),
            76u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x10))
            .wrapping_add(8),
            77u64,
        );
        m.w_u64(
            ((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */),
            0x80000u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x10),
            0x80000u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x20))
            .wrapping_add(8),
            24u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x30))
            .wrapping_add(8),
            25u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x40))
            .wrapping_add(8),
            71u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x40),
            0x517fdu64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x50))
            .wrapping_add(8),
            8u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x50),
            0u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x60))
            .wrapping_add(8),
            9u64,
        );
        m.w_u64(
            (((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x60),
            0u64,
        );
        m.w_u64(
            ((((this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                .wrapping_add((i as u32).wrapping_mul(0xb0)))
            .wrapping_add(0x20 /* WBUF_CLEAR_PKT::ad */))
            .wrapping_add(0x70))
            .wrapping_add(8),
            63u64,
        );
        i = i.wrapping_add(1i32);
    }
    {
        let __a = this.wrapping_add(off!(classSYSTEM, mpDisp));
        let __v = (this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */)).wrapping_add(
            (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::m0a */)) as u32).wrapping_mul(0x38),
        );
        m.w_u32(__a, __v);
    }
    {
        let __a = this.wrapping_add(0x213c /* classSYSTEM::mpClear */);
        let __v = (this.wrapping_add(0x2920 /* classSYSTEM::mClear */)).wrapping_add(
            (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::m0a */)) as u32).wrapping_mul(0xb0),
        );
        m.w_u32(__a, __v);
    }
    m.leave(fp);
}

pub(super) fn run_1e8fc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        wbuf_make_init_tag_1e8fc0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i16,
            rt_arg(int, 2) as i16,
            rt_arg(int, 3) as i16,
            rt_arg(int, 4) as i16,
            rt_arg(int, 5) as i16,
            rt_arg(int, 6) as i16,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mpDisp) == 0x2140);
    assert!(core::mem::offset_of!(sor_types::sceGsDBuffDc, disp) == 0x0);
    assert!(core::mem::offset_of!(sor_types::sceGsDispEnv, pmode) == 0x0);
};

/// `classSYSTEM::wbuf_swap` at `0x1e92d0` (340 bytes), from `c_system/1e92d0_wbuf_swap.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn wbuf_swap_1e92d0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    wbuf_swap_1e92d0_body(&mut m, this)
}

fn wbuf_swap_1e92d0_body(m: &mut Mem<'_>, this: u32) {
    let mut pSe: u32 = 0u32;
    let mut wb_id: i32 = 0i32;
    let mut pDmaEn: u32 = 0u32;
    let mut pEnd: u32 = 0u32;
    let mut pXy_ofs: u32 = 0u32;
    let mut Ofs_y: i16 = 0i16;
    wb_id = ((m.r_u8(this.wrapping_add(0xa /* classSYSTEM::m0a */)) as i32) ^ 1i32);
    's0: {
        match (m.r_u8(this.wrapping_add(0xb /* classSYSTEM::m0b */)) as i32) {
            0i32 => {
                pSe = (this.wrapping_add(0x2720 /* classSYSTEM::mDraw */))
                    .wrapping_add((wb_id as u32).wrapping_mul(0x100));
                pEnd = pSe.wrapping_add(0xf0 /* WBUF_DRAW_PKT::endtag */);
            }
            1i32 | 2i32 => {
                pSe = (this.wrapping_add(0x2920 /* classSYSTEM::mClear */))
                    .wrapping_add((wb_id as u32).wrapping_mul(0xb0));
                pEnd = pSe.wrapping_add(0xa0 /* WBUF_CLEAR_PKT::endtag */);
            }
            _ => {}
        }
    }
    Ofs_y = (((m.r_u32(0x12001000u32)).wrapping_shr(10u32) & 8u32).wrapping_add(0x7900u32) as i16);
    pXy_ofs = ((((pSe.wrapping_add(0x20 /* SWAP_GS_ENV::ad */)).wrapping_add(0x20) as u32)
        | 0x30000000u32) as u32);
    m.w_u16(pXy_ofs, 0x7000u16);
    m.w_u16(pXy_ofs.wrapping_add(4), (Ofs_y as u16));
    m.w_u16(pXy_ofs.wrapping_add(0x10), 0x7000u16);
    m.w_u16(pXy_ofs.wrapping_add(0x14), (Ofs_y as u16));
    pXy_ofs =
        (((this.wrapping_add(0x22a0 /* classSYSTEM::m22a0 */) as u32) | 0x30000000u32) as u32);
    m.w_u16(pXy_ofs, 0x7000u16);
    m.w_u16(pXy_ofs.wrapping_add(4), (Ofs_y as u16));
    m.w_u16(pXy_ofs.wrapping_add(0x10), 0x7000u16);
    m.w_u16(pXy_ofs.wrapping_add(0x14), (Ofs_y as u16));
    {
        let __t1: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
        let __t2: u32 = pSe;
        let __t3: u32 = pEnd;
        let __t4: u32 = 0u32;
        {
            let _ = m.call(
                0x21ec20,
                &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), rt::sx(__t4)],
                &[],
            );
        }
    };
    {
        let __a = 0x12000000u32;
        let __v = m.r_u64(
            ((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */))
                .wrapping_add((wb_id as u32).wrapping_mul(0x38))/* WBUF_DISP::disp */)
            .wrapping_add(off!(sceGsDispEnv, pmode)),
        );
        m.w_u64(__a, __v);
    }
    {
        let __a = 0x12000080u32;
        let __v = m.r_u64(
            (((this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */))
                .wrapping_add((wb_id as u32).wrapping_mul(0x38)))
            .wrapping_add(0x28 /* WBUF_DISP::pad */))
            .wrapping_add(8),
        );
        m.w_u64(__a, __v);
    }
    m.w_u64(
        this.wrapping_add(0x2280 /* classSYSTEM::m2280 */),
        0x80000u64,
    );
    m.w_u64(
        this.wrapping_add(0x2290 /* classSYSTEM::m2290 */),
        0x80000u64,
    );
    m.w_u32(
        this.wrapping_add(off!(classSYSTEM, mpDisp)),
        (this.wrapping_add(0x26b0 /* classSYSTEM::mDisp */))
            .wrapping_add((wb_id as u32).wrapping_mul(0x38)),
    );
    m.w_u32(this.wrapping_add(0x213c /* classSYSTEM::mpClear */), pSe);
    m.w_u64(
        this.wrapping_add(0x2360 /* classSYSTEM::m2360 */),
        0x624020700u64,
    );
    m.w_u64(
        this.wrapping_add(0x2368 /* classSYSTEM::m2368 */),
        0x624020000u64,
    );
}

pub(super) fn run_1e92d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        wbuf_swap_1e92d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mDisplay_list) == 0x23b0);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mpDisp) == 0x2140);
    assert!(core::mem::offset_of!(sor_types::sceGsDispEnv, pmode) == 0x0);
};

/// `classSYSTEM::init` at `0x1e9430` (2680 bytes), from `c_system/1e9430_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_1e9430(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    init_1e9430_body(&mut m, this)
}

fn init_1e9430_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(1);
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    let mut pTbl: u32 = 0u32;
    {
        let __a = this.wrapping_add(off!(classSYSTEM, mThread_id));
        let __v = (m.call(0x10ebd0, &[], &[]).0 as i32);
        m.w_i32(__a, __v);
    }
    {
        let __t1: i32 = m.r_i32(this.wrapping_add(off!(classSYSTEM, mThread_id)));
        let __t2: i32 = 5i32;
        {
            let _ = m.call(0x10eb70, &[__t1 as i64 as u64, __t2 as i64 as u64], &[]);
        }
    };
    m.w_i32(0x524658u32, (-1i32));
    {
        let __t3: u32 = 0x551c00u32;
        {
            let _ = m.call(0x2f2450, &[rt::sx(__t3)], &[]);
        }
    };
    {
        let __t4: i32 = 1i32;
        {
            let _ = m.call(0x101f30, &[__t4 as i64 as u64], &[]);
        }
    };
    {
        let _ = m.call(0x103ce8, &[], &[]);
    };
    {
        let _ = m.call(0x100568, &[], &[]);
    };
    {
        let __t5: u8 = 0u8;
        let __t6: u8 = 0u8;
        let __t7: u8 = 0u8;
        let __t8: u8 = 0u8;
        {
            let _ = m.call(
                0x1e7d00,
                &[__t5 as u64, __t6 as u64, __t7 as u64, __t8 as u64],
                &[],
            );
        }
    };
    {
        let __t9: u32 = this;
        let __t10: i32 = (m.r_u8(0x551402u32) as i32);
        {
            let _ = m.call(0x1e8750, &[rt::sx(__t9), __t10 as i64 as u64], &[]);
        }
    };
    {
        let __t11: u32 = this;
        let __t12: i16 = 0i16;
        let __t13: i16 = 0x200i16;
        let __t14: i16 = ((if ((m.r_u8(0x551402u32) as i32) == 1i32) {
            224i32
        } else {
            0x100i32
        }) as i16);
        let __t15: i16 = 2i16;
        let __t16: i16 = 49i16;
        let __t17: i16 = 1i16;
        {
            let _ = m.call(
                0x1e8fc0,
                &[
                    rt::sx(__t11),
                    __t12 as i64 as u64,
                    __t13 as i64 as u64,
                    __t14 as i64 as u64,
                    __t15 as i64 as u64,
                    __t16 as i64 as u64,
                    __t17 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t18: u32 = this;
        {
            let _ = m.call(0x1e8c20, &[rt::sx(__t18)], &[]);
        }
    };
    m.w_i32(this.wrapping_add(0x2bf8 /* classSYSTEM::m2bf8 */), 0i32);
    m.w_i32(this.wrapping_add(0x60), 0i32);
    m.w_i32(this.wrapping_add(0x5c), 0i32);
    m.w_i32(this.wrapping_add(0x58), 0i32);
    m.w_i32(this.wrapping_add(0xc /* classSYSTEM::mC */), 0i32);
    m.w_i32(this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */), 0i32);
    m.w_i32(this.wrapping_add(0x2c /* classSYSTEM::m2c */), 0i32);
    m.w_i32(this.wrapping_add(0x28 /* classSYSTEM::m28 */), 0i32);
    m.w_i32(this.wrapping_add(0x44), 0i32);
    m.w_i32(this.wrapping_add(0x30), 0i32);
    m.w_i32(this.wrapping_add(0x48), 0i32);
    m.w_i32(this.wrapping_add(0x34), 0i32);
    m.w_i32(this.wrapping_add(0x4c), 0i32);
    m.w_i32(this.wrapping_add(0x38), 0i32);
    m.w_i32(this.wrapping_add(0x50), 0i32);
    m.w_i32(this.wrapping_add(0x3c), 0i32);
    m.w_i32(this.wrapping_add(0x54), 0i32);
    m.w_i32(this.wrapping_add(0x40), 0i32);
    m.w_u8(this.wrapping_add(0xb /* classSYSTEM::mB */), 0u8);
    {
        let __t19: u32 = 0x4be200u32;
        let __t20: i32 = 0i32;
        let __t21: u32 = 0x3b0u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t19), __t20 as i64 as u64, rt::sx(__t21)],
                &[],
            );
        }
    };
    m.w_u8(0x4be2d8u32, 0u8);
    m.w_u16(0x4be2eeu32, 0xffffu16);
    m.w_u16(0x4be2f0u32, 0xffffu16);
    m.w_u16(0x4be2f2u32, 0xffffu16);
    {
        let __t22: u32 = 0x4be570u32;
        {
            let _ = m.call(0x103328, &[rt::sx(__t22)], &[]);
        }
    };
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) | 0x8000000u32);
        m.w_u32(__a, __v);
    }
    m.w_u64(
        this.wrapping_add(0x2370 /* classSYSTEM::mGs_reg */),
        0x664020078u64,
    );
    m.w_u32(0x4ec270u32, 0x873ca9e4u32);
    m.w_u32(0x4ec274u32, 0x873ca9e4u32);
    m.w_u32(0x4ec278u32, 0x873ca9e4u32);
    {
        let __t23: u32 = 0x544840u32;
        let __t24: u32 = 0x7d3u32;
        {
            let _ = m.call(0x2b0600, &[rt::sx(__t23), rt::sx(__t24)], &[]);
        }
    };
    {
        // classMATH_TBL math_tbl; (the constructor of the local at sp+140)
        let _ = super::lcall(m, fp, 0x10, 0x2affe0, &[rt::sx(fp)], &[]);
    };
    {
        let _ = m.call(0x109790, &[], &[]);
    };
    {
        let __t25: u32 = this.wrapping_add(off!(classSYSTEM, mHeap));
        let __t26: u32 = 0x6b8000u32;
        let __t27: u32 = 0xf0000u32;
        {
            let _ = m.call(
                0x12c7d0,
                &[rt::sx(__t25), rt::sx(__t26), rt::sx(__t27)],
                &[],
            );
        }
    };
    {
        let __t28: u32 = 0x4bd6c0u32;
        let __t29: u32 = 0x1c12000u32;
        let __t30: u32 = 0x3c9800u32;
        {
            let _ = m.call(
                0x12c7d0,
                &[rt::sx(__t28), rt::sx(__t29), rt::sx(__t30)],
                &[],
            );
        }
    };
    {
        let __t31: u32 = 0x4bd6f0u32;
        let __t32: u32 = 0xa90000u32;
        let __t33: u32 = 0xa0000u32;
        {
            let _ = m.call(
                0x12c7d0,
                &[rt::sx(__t31), rt::sx(__t32), rt::sx(__t33)],
                &[],
            );
        }
    };
    m.w_u32(
        this.wrapping_add(0x2c04 /* classSYSTEM::m2c04 */),
        0xf85000u32,
    );
    m.w_u32(
        this.wrapping_add(0x2c08 /* classSYSTEM::m2c08 */),
        0x1c12000u32,
    );
    m.w_u32(
        this.wrapping_add(0x2c04 /* classSYSTEM::m2c04 */),
        0xf85000u32,
    );
    m.w_i16(0x4be34au32, 0x800i16);
    m.w_i16(0x4be348u32, 0x800i16);
    m.w_i16(0x4be34eu32, 0x800i16);
    m.w_i16(0x4be34cu32, 0x800i16);
    m.w_i16(0x4be3d2u32, 0x800i16);
    m.w_i16(0x4be3d0u32, 0x800i16);
    m.w_i16(0x4be3d6u32, 0x800i16);
    m.w_i16(0x4be3d4u32, 0x800i16);
    m.w_i16(0x4be45au32, 0x800i16);
    m.w_i16(0x4be458u32, 0x800i16);
    m.w_i16(0x4be45eu32, 0x800i16);
    m.w_i16(0x4be45cu32, 0x800i16);
    m.w_i16(0x4be4e2u32, 0x800i16);
    m.w_i16(0x4be4e0u32, 0x800i16);
    m.w_i16(0x4be4e6u32, 0x800i16);
    m.w_i16(0x4be4e4u32, 0x800i16);
    j = 0i32;
    'l0: loop {
        m.step();
        if !(j < 4i32) {
            break;
        }
        pTbl = 0x4be200u32.wrapping_add((j.wrapping_mul(136i32) as u32));
        i = 0i32;
        'l1: loop {
            m.step();
            if !(i < 13i32) {
                break;
            }
            m.w_i16(
                (pTbl.wrapping_add(0x154 /* LIGHT_TBL::mEnt */))
                    .wrapping_add((i as u32).wrapping_mul(8)), /* LIGHT_ENT::m0 */
                (-1i16),
            );
            m.w_i16(
                ((pTbl.wrapping_add(0x154 /* LIGHT_TBL::mEnt */))
                    .wrapping_add((i as u32).wrapping_mul(8)))
                .wrapping_add(2 /* LIGHT_ENT::m2 */),
                0i16,
            );
            m.w_u16(
                ((pTbl.wrapping_add(0x154 /* LIGHT_TBL::mEnt */))
                    .wrapping_add((i as u32).wrapping_mul(8)))
                .wrapping_add(6 /* LIGHT_ENT::m6 */),
                0xffffu16,
            );
            i = i.wrapping_add(1i32);
        }
        if (({
            let __t34: u16 = m.r_u16(pTbl.wrapping_add(0x138 /* LIGHT_TBL::mAttr */));
            init_1e9430__light_kind(m, __t34)
        } as i32)
            == 1i32)
        {
            {
                let __a = (pTbl.wrapping_add(0x154 /* LIGHT_TBL::mEnt */)).wrapping_add(0x60) /* LIGHT_ENT::m0 */;
                let __v = m.r_i16(0x4be55au32);
                m.w_i16(__a, __v);
            }
            m.w_i16(
                ((pTbl.wrapping_add(0x154 /* LIGHT_TBL::mEnt */)).wrapping_add(0x60))
                    .wrapping_add(2 /* LIGHT_ENT::m2 */),
                0i16,
            );
            m.w_u16(
                ((pTbl.wrapping_add(0x154 /* LIGHT_TBL::mEnt */)).wrapping_add(0x60))
                    .wrapping_add(6 /* LIGHT_ENT::m6 */),
                0xffffu16,
            );
        }
        j = j.wrapping_add(1i32);
    }
    m.w_u8(0x4be2fcu32, 1u8);
    {
        let __t35: u32 = 0x4e7ce0u32;
        {
            let _ = m.call(0x1d3720, &[rt::sx(__t35)], &[]);
        }
    };
    {
        let __t36: i32 = 0i32;
        {
            let _ = m.call(0x1122a0, &[__t36 as i64 as u64], &[]);
        }
    };
    {
        let __t37: i32 = 0i32;
        {
            let _ = m.call(0x1206b8, &[__t37 as i64 as u64], &[]);
        }
    };
    {
        let __t38: i32 = 2i32;
        {
            let _ = m.call(0x121110, &[__t38 as i64 as u64], &[]);
        }
    };
    {
        let __t39: u32 = 0x49e8e0u32;
        {
            let _ = m.call(0x1119c8, &[rt::sx(__t39)], &[]);
        }
    };
    'l0: while !({
        let __t40: u32 = 0x49e920u32;
        (m.call(0x118410, &[rt::sx(__t40)], &[]).0 as i32)
    } != 0)
    {
        m.step();
    }
    'l0: while !((m.call(0x1183c0, &[], &[]).0 as i32) != 0) {
        m.step();
    }
    {
        let __t41: i32 = 0i32;
        {
            let _ = m.call(0x1122a0, &[__t41 as i64 as u64], &[]);
        }
    };
    {
        let __t42: i32 = 0i32;
        {
            let _ = m.call(0x1206b8, &[__t42 as i64 as u64], &[]);
        }
    };
    {
        let __t43: i32 = 2i32;
        {
            let _ = m.call(0x121110, &[__t43 as i64 as u64], &[]);
        }
    };
    {
        let __t44: i32 = 0i32;
        {
            let _ = m.call(0x120bb8, &[__t44 as i64 as u64], &[]);
        }
    };
    {
        let _ = m.call(0x116f90, &[], &[]);
    };
    {
        let _ = m.call(0x117670, &[], &[]);
    };
    {
        let _ = m.call(0x113e00, &[], &[]);
    };
    'l0: while ({
        let __t45: u32 = 0x49e940u32;
        let __t46: i32 = 0i32;
        let __t47: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t45), __t46 as i64 as u64, rt::sx(__t47)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t48: u32 = 0x49e970u32;
        let __t49: i32 = 0i32;
        let __t50: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t48), __t49 as i64 as u64, rt::sx(__t50)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t51: u32 = 0x49e990u32;
        let __t52: i32 = 0i32;
        let __t53: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t51), __t52 as i64 as u64, rt::sx(__t53)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t54: u32 = 0x49e9b0u32;
        let __t55: i32 = 0i32;
        let __t56: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t54), __t55 as i64 as u64, rt::sx(__t56)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t57: u32 = 0x49e9d0u32;
        let __t58: i32 = 0i32;
        let __t59: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t57), __t58 as i64 as u64, rt::sx(__t59)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t60: u32 = 0x49e9f0u32;
        let __t61: i32 = 0i32;
        let __t62: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t60), __t61 as i64 as u64, rt::sx(__t62)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t63: u32 = 0x49ea10u32;
        let __t64: i32 = 0i32;
        let __t65: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t63), __t64 as i64 as u64, rt::sx(__t65)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t66: u32 = 0x49ea30u32;
        let __t67: i32 = 0i32;
        let __t68: u32 = 0x49e960u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t66), __t67 as i64 as u64, rt::sx(__t68)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    {
        let __t69: u32 = 0x504cc0u32;
        let __t70: u32 = 0u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t69), rt::sx(__t70)], &[]);
        }
    };
    {
        let __a = 0x4be2d0u32;
        let __v = {
            let __t71: u8 = 0u8;
            let __t72: u32 = 0x0u32;
            let __t73: u32 = 0u32;
            (m.call(0x27e330, &[__t71 as u64, rt::sx(__t72), rt::sx(__t73)], &[])
                .0 as i32)
        };
        m.w_i32(__a, __v);
    }
    {
        let __a = 0x4be2d4u32;
        let __v = {
            let __t74: u8 = 2u8;
            let __t75: u32 = 0xba0000u32;
            let __t76: u32 = 0xc0000u32;
            (m.call(0x27e330, &[__t74 as u64, rt::sx(__t75), rt::sx(__t76)], &[])
                .0 as i32)
        };
        m.w_i32(__a, __v);
    }
    {
        let __t77: u32 = 0x504cc0u32;
        let __t78: u32 = 1u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t77), rt::sx(__t78)], &[]);
        }
    };
    {
        let __t79: u32 = 0x4b1bf8u32;
        {
            let _ = m.call(0x158ba0, &[rt::sx(__t79)], &[]);
        }
    };
    {
        let __t80: u32 = 0x4bd720u32;
        {
            let _ = m.call(0x12e350, &[rt::sx(__t80)], &[]);
        }
    };
    {
        let __t81: u32 = ((0x1ff8000u32 as u32).wrapping_sub(0x1c00u32) as u32);
        let __t82: i32 = 0i32;
        let __t83: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t81), __t82 as i64 as u64, rt::sx(__t83)],
                &[],
            );
        }
    };
    {
        let __t84: u32 = ((0x1ff8000u32 as u32).wrapping_sub(0x11800u32) as u32);
        let __t85: i32 = 0i32;
        let __t86: u32 = 0xfc00u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t84), __t85 as i64 as u64, rt::sx(__t86)],
                &[],
            );
        }
    };
    {
        let __t87: u32 = ((0x1ff8000u32 as u32).wrapping_sub(0x13400u32) as u32);
        let __t88: i32 = 0i32;
        let __t89: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t87), __t88 as i64 as u64, rt::sx(__t89)],
                &[],
            );
        }
    };
    {
        let __t90: u32 = ((0x1ff8000u32 as u32).wrapping_sub(0x15000u32) as u32);
        let __t91: i32 = 0i32;
        let __t92: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t90), __t91 as i64 as u64, rt::sx(__t92)],
                &[],
            );
        }
    };
    {
        let __t93: u32 = ((0x1ff8000u32 as u32).wrapping_sub(0x16c00u32) as u32);
        let __t94: i32 = 0i32;
        let __t95: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t93), __t94 as i64 as u64, rt::sx(__t95)],
                &[],
            );
        }
    };
    {
        let __t96: u32 = 0x4bd720u32;
        let __t97: u32 = 0u32;
        let __t98: u32 = (0x1ff8000u32 as u32).wrapping_sub(0x1c00u32);
        let __t99: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x12e330,
                &[rt::sx(__t96), rt::sx(__t97), rt::sx(__t98), rt::sx(__t99)],
                &[],
            );
        }
    };
    {
        let __t100: u32 = 0x4bd720u32;
        let __t101: u32 = 1u32;
        let __t102: u32 = (0x1ff8000u32 as u32).wrapping_sub(0x11800u32);
        let __t103: u32 = 0xfc00u32;
        {
            let _ = m.call(
                0x12e330,
                &[
                    rt::sx(__t100),
                    rt::sx(__t101),
                    rt::sx(__t102),
                    rt::sx(__t103),
                ],
                &[],
            );
        }
    };
    {
        let __t104: u32 = 0x4bd720u32;
        let __t105: u32 = 2u32;
        let __t106: u32 = (0x1ff8000u32 as u32).wrapping_sub(0x13400u32);
        let __t107: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x12e330,
                &[
                    rt::sx(__t104),
                    rt::sx(__t105),
                    rt::sx(__t106),
                    rt::sx(__t107),
                ],
                &[],
            );
        }
    };
    {
        let __t108: u32 = 0x4bd720u32;
        let __t109: u32 = 3u32;
        let __t110: u32 = (0x1ff8000u32 as u32).wrapping_sub(0x15000u32);
        let __t111: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x12e330,
                &[
                    rt::sx(__t108),
                    rt::sx(__t109),
                    rt::sx(__t110),
                    rt::sx(__t111),
                ],
                &[],
            );
        }
    };
    {
        let __t112: u32 = 0x4bd720u32;
        let __t113: u32 = 4u32;
        let __t114: u32 = (0x1ff8000u32 as u32).wrapping_sub(0x16c00u32);
        let __t115: u32 = 0x1c00u32;
        {
            let _ = m.call(
                0x12e330,
                &[
                    rt::sx(__t112),
                    rt::sx(__t113),
                    rt::sx(__t114),
                    rt::sx(__t115),
                ],
                &[],
            );
        }
    };
    {
        let __t116: u32 = 0x4ecd50u32;
        {
            let _ = m.call(0x1300f0, &[rt::sx(__t116)], &[]);
        }
    };
    {
        let __t117: u32 = 0x4ecd50u32;
        let __t118: u32 = 0u32;
        let __t119: u32 = 0x1d00u32;
        let __t120: u16 = 160u16;
        {
            let _ = m.call(
                0x1300d0,
                &[
                    rt::sx(__t117),
                    rt::sx(__t118),
                    rt::sx(__t119),
                    __t120 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t121: u32 = 0x4ecd50u32;
        let __t122: u32 = 2u32;
        let __t123: u32 = 0x1da0u32;
        let __t124: u16 = 0x130u16;
        {
            let _ = m.call(
                0x1300d0,
                &[
                    rt::sx(__t121),
                    rt::sx(__t122),
                    rt::sx(__t123),
                    __t124 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t125: u32 = 0x4ecd50u32;
        let __t126: u32 = 3u32;
        let __t127: u32 = 0x1ed0u32;
        let __t128: u16 = 16u16;
        {
            let _ = m.call(
                0x1300d0,
                &[
                    rt::sx(__t125),
                    rt::sx(__t126),
                    rt::sx(__t127),
                    __t128 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t129: u32 = 0x4ecd50u32;
        let __t130: u32 = 1u32;
        let __t131: u32 = 0x1ee0u32;
        let __t132: u16 = 16u16;
        {
            let _ = m.call(
                0x1300d0,
                &[
                    rt::sx(__t129),
                    rt::sx(__t130),
                    rt::sx(__t131),
                    __t132 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t133: u32 = 0x4ecd50u32;
        let __t134: u32 = 4u32;
        let __t135: u32 = 0x1ef0u32;
        let __t136: u16 = 12u16;
        {
            let _ = m.call(
                0x1300d0,
                &[
                    rt::sx(__t133),
                    rt::sx(__t134),
                    rt::sx(__t135),
                    __t136 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t137: u32 = 0x4ecd50u32;
        let __t138: u8 = 0u8;
        let __t139: u32 = 0x1f00u32;
        let __t140: u16 = 0x6c0u16;
        let __t141: u16 = 0u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t137),
                    __t138 as u64,
                    rt::sx(__t139),
                    __t140 as u64,
                    __t141 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t142: u32 = 0x4ecd50u32;
        let __t143: u8 = 1u8;
        let __t144: u32 = 0x1600u32;
        let __t145: u16 = 0x700u16;
        let __t146: u16 = 0u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t142),
                    __t143 as u64,
                    rt::sx(__t144),
                    __t145 as u64,
                    __t146 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t147: u32 = 0x4ecd50u32;
        let __t148: u8 = 3u8;
        let __t149: u32 = 0x2900u32;
        let __t150: u16 = 0x1700u16;
        let __t151: u16 = 2u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t147),
                    __t148 as u64,
                    rt::sx(__t149),
                    __t150 as u64,
                    __t151 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t152: u32 = 0x4ecd50u32;
        let __t153: u8 = 4u8;
        let __t154: u32 = 0xf00u32;
        let __t155: u16 = 0x700u16;
        let __t156: u16 = 2u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t152),
                    __t153 as u64,
                    rt::sx(__t154),
                    __t155 as u64,
                    __t156 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t157: u32 = 0x4ecd50u32;
        let __t158: u8 = 5u8;
        let __t159: u32 = 0xf00u32;
        let __t160: u16 = 0x700u16;
        let __t161: u16 = 2u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t157),
                    __t158 as u64,
                    rt::sx(__t159),
                    __t160 as u64,
                    __t161 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t162: u32 = 0x4ecd50u32;
        let __t163: u8 = 6u8;
        let __t164: u32 = 0xf00u32;
        let __t165: u16 = 0x700u16;
        let __t166: u16 = 2u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t162),
                    __t163 as u64,
                    rt::sx(__t164),
                    __t165 as u64,
                    __t166 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t167: u32 = 0x4ecd50u32;
        let __t168: u8 = 7u8;
        let __t169: u32 = 0xf00u32;
        let __t170: u16 = 0x700u16;
        let __t171: u16 = 2u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t167),
                    __t168 as u64,
                    rt::sx(__t169),
                    __t170 as u64,
                    __t171 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t172: u32 = 0x4ecd50u32;
        let __t173: u8 = 8u8;
        let __t174: u32 = 0xf00u32;
        let __t175: u16 = 0x700u16;
        let __t176: u16 = 4u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t172),
                    __t173 as u64,
                    rt::sx(__t174),
                    __t175 as u64,
                    __t176 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t177: u32 = 0x4ecd50u32;
        let __t178: u8 = 9u8;
        let __t179: u32 = 0xf00u32;
        let __t180: u16 = 0x700u16;
        let __t181: u16 = 3u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t177),
                    __t178 as u64,
                    rt::sx(__t179),
                    __t180 as u64,
                    __t181 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t182: u32 = 0x4ecd50u32;
        let __t183: u8 = 2u8;
        let __t184: u32 = 0x25c0u32;
        let __t185: u16 = 0x340u16;
        let __t186: u16 = 1u16;
        {
            let _ = m.call(
                0x130060,
                &[
                    rt::sx(__t182),
                    __t183 as u64,
                    rt::sx(__t184),
                    __t185 as u64,
                    __t186 as u64,
                ],
                &[],
            );
        }
    };
    m.w_i32(0x10000010u32, 139i32);
    {
        let __t187: u32 = 0x4f07f0u32;
        let __t188: u32 = this.wrapping_add(0x68 /* classSYSTEM::mOt0 */);
        let __t189: u32 = 0x400u32;
        {
            let _ = m.call(
                0x137980,
                &[rt::sx(__t187), rt::sx(__t188), rt::sx(__t189)],
                &[],
            );
        }
    };
    {
        let __t190: u32 = 0x4f0800u32;
        let __t191: u32 = this.wrapping_add(0x2068 /* classSYSTEM::mOt1 */);
        let __t192: u32 = 8u32;
        {
            let _ = m.call(
                0x137980,
                &[rt::sx(__t190), rt::sx(__t191), rt::sx(__t192)],
                &[],
            );
        }
    };
    {
        let __t193: u32 = 0x4f0810u32;
        let __t194: u32 = this.wrapping_add(0x20a8 /* classSYSTEM::mOt2 */);
        let __t195: u32 = 8u32;
        {
            let _ = m.call(
                0x137980,
                &[rt::sx(__t193), rt::sx(__t194), rt::sx(__t195)],
                &[],
            );
        }
    };
    {
        let __t196: u32 = 0x4f0820u32;
        let __t197: u32 = this.wrapping_add(0x20e8 /* classSYSTEM::mOt3 */);
        let __t198: u32 = 8u32;
        {
            let _ = m.call(
                0x137980,
                &[rt::sx(__t196), rt::sx(__t197), rt::sx(__t198)],
                &[],
            );
        }
    };
    {
        let __t199: u32 = 0x4b1c20u32;
        {
            let _ = m.call(0x2b2550, &[rt::sx(__t199)], &[]);
        }
    };
    {
        let __t200: u32 = 0x4e7490u32;
        {
            let _ = m.call(0x18fdc0, &[rt::sx(__t200)], &[]);
        }
    };
    {
        let __t201: u32 = this.wrapping_add(0x23b0 /* classSYSTEM::mDisp_list */);
        {
            let _ = m.call(0x21ecf0, &[rt::sx(__t201)], &[]);
        }
    };
    {
        let __t202: u32 = 0x4d3610u32;
        {
            let _ = m.call(0x14d750, &[rt::sx(__t202)], &[]);
        }
    };
    {
        let __t203: u32 = 0x4c3520u32;
        {
            let _ = m.call(0x13d060, &[rt::sx(__t203)], &[]);
        }
    };
    {
        let __t204: u32 = 0x4f0830u32;
        let __t205: u8 = 0u8;
        let __t206: u32 = 3u32;
        {
            let _ = m.call(
                0x219580,
                &[rt::sx(__t204), __t205 as u64, rt::sx(__t206)],
                &[],
            );
        }
    };
    {
        let __t207: u32 = 0x53e080u32;
        {
            let _ = m.call(0x2abe20, &[rt::sx(__t207)], &[]);
        }
    };
    {
        let __t208: u32 = 0x503b80u32;
        {
            let _ = m.call(0x226b10, &[rt::sx(__t208)], &[]);
        }
    };
    {
        let __t209: u32 = 0x4bc400u32;
        {
            let _ = m.call(0x12e010, &[rt::sx(__t209)], &[]);
        }
    };
    {
        let __t210: i32 = 0i32;
        let __t211: u32 = 0u32;
        {
            let _ = m.call(0x1e8160, &[__t210 as i64 as u64, rt::sx(__t211)], &[]);
        }
    };
    {
        let __t212: i32 = 1i32;
        let __t213: u32 = 0u32;
        {
            let _ = m.call(0x1e8160, &[__t212 as i64 as u64, rt::sx(__t213)], &[]);
        }
    };
    {
        let __t214: i32 = 2i32;
        let __t215: u32 = 0u32;
        {
            let _ = m.call(0x1e8160, &[__t214 as i64 as u64, rt::sx(__t215)], &[]);
        }
    };
    {
        let __t216: i32 = 3i32;
        let __t217: u32 = 0u32;
        {
            let _ = m.call(0x1e8160, &[__t216 as i64 as u64, rt::sx(__t217)], &[]);
        }
    };
    {
        let __t218: u32 = 0x550140u32;
        {
            let _ = m.call(0x2ee690, &[rt::sx(__t218)], &[]);
        }
    };
    {
        let __t219: u32 = 0x4bc400u32;
        let __t220: i32 = 0i32;
        let __t221: i32 = 0i32;
        let __t222: i32 = 0i32;
        {
            let _ = m.call(
                0x12de60,
                &[
                    rt::sx(__t219),
                    __t220 as i64 as u64,
                    __t221 as i64 as u64,
                    __t222 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t223: u32 = 0x4bc400u32;
        let __t224: i32 = 1i32;
        let __t225: i32 = 1i32;
        let __t226: i32 = 0i32;
        {
            let _ = m.call(
                0x12de60,
                &[
                    rt::sx(__t223),
                    __t224 as i64 as u64,
                    __t225 as i64 as u64,
                    __t226 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t227: u32 = 0x4bc400u32;
        let __t228: i32 = 2i32;
        let __t229: i32 = 2i32;
        let __t230: i32 = 0i32;
        {
            let _ = m.call(
                0x12de60,
                &[
                    rt::sx(__t227),
                    __t228 as i64 as u64,
                    __t229 as i64 as u64,
                    __t230 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t231: u32 = 0x4bc400u32;
        let __t232: i32 = 3i32;
        let __t233: i32 = 3i32;
        let __t234: i32 = 0i32;
        {
            let _ = m.call(
                0x12de60,
                &[
                    rt::sx(__t231),
                    __t232 as i64 as u64,
                    __t233 as i64 as u64,
                    __t234 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t235: u32 = 0x4bc400u32;
        let __t236: i32 = 4i32;
        let __t237: i32 = 4i32;
        let __t238: i32 = 0i32;
        {
            let _ = m.call(
                0x12de60,
                &[
                    rt::sx(__t235),
                    __t236 as i64 as u64,
                    __t237 as i64 as u64,
                    __t238 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t239: u32 = 0x4be5b0u32;
        {
            let _ = m.call(0x138ad0, &[rt::sx(__t239)], &[]);
        }
    };
    {
        let __t240: u32 = 0x4bd8c0u32;
        let __t241: u32 = 0x4c8a60u32;
        let __t242: u32 = 0x0u32;
        {
            let _ = m.call(
                0x154f90,
                &[rt::sx(__t240), rt::sx(__t241), rt::sx(__t242)],
                &[],
            );
        }
    };
    {
        let __t243: u32 = 0x4ff610u32;
        {
            let _ = m.call(0x20e360, &[rt::sx(__t243)], &[]);
        }
    };
    {
        let __t244: u32 = 0x4bd720u32;
        let __t245: u8 = 1u8;
        let __t246: u32 = 0x32c080u32;
        {
            let _ = m.call(
                0x12e1f0,
                &[rt::sx(__t244), __t245 as u64, rt::sx(__t246)],
                &[],
            );
        }
    };
    {
        let __t247: u32 = ((0x1ff8000u32 as u32).wrapping_sub(0x1a800u32) as u32);
        let __t248: u32 = 0x2000u32;
        {
            let _ = m.call(0x281e10, &[rt::sx(__t247), rt::sx(__t248)], &[]);
        }
    };
    m.leave(fp);
}

fn init_1e9430__light_kind(m: &mut Mem<'_>, mut attr: u16) -> u8 {
    let mut k: i32 = 0i32;
    let mut b: u8 = 0u8;
    k = ((attr as i32).wrapping_shr(4u32) & 15i32);
    b = 1u8;
    if ((k != 0i32) && (k != 3i32)) {
        b = 0u8;
    }
    return ((if (b != 0) {
        0i32
    } else {
        (if (k == 1i32) { 1i32 } else { 2i32 })
    }) as u8);
}

pub(super) fn run_1e9430(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_1e9430_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mHeap) == 0x237c);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mThread_id) == 0x4);
};

/// `classSYSTEM::main_loop` at `0x1e9eb0` (1316 bytes), from `c_system/1e9eb0_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_1e9eb0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_1e9eb0_body(&mut m, this)
}

fn main_loop_1e9eb0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x10);
    let mut sys_timer_add: i32 = 0i32;
    let mut pReg: u32 = 0u32;
    {
        let __t1: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55b0, &[rt::sx(__t1)], &[]);
        }
    };
    let _ = {
        let __t2: u32 = 0x1e8f50u32;
        (m.call(0x101848, &[rt::sx(__t2)], &[]).0 as i32)
    };
    'l0: loop {
        m.step();
        if (({
            let __t3: u32 = 0x4bd720u32;
            let __t4: u32 = 1u32;
            (m.call(0x12e0e0, &[rt::sx(__t3), rt::sx(__t4)], &[]).0 as i32)
        } != 0i32)
            && ((m.r_u32(0x4bd774u32) as u32) == (0x144150u32 as u32)))
        {
            {
                let __t5 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t5;
                    let __v = (m.r_u32(__t5) | 1u32);
                    m.w_u32(__a, __v);
                }
            }
        } else {
            {
                let __t6 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t6;
                    let __v = (m.r_u32(__t6) & 0xfffffffeu32);
                    m.w_u32(__a, __v);
                }
            }
        }
        if (({
            let __t7: u32 = 0x4bd720u32;
            let __t8: u32 = 2u32;
            (m.call(0x12e0e0, &[rt::sx(__t7), rt::sx(__t8)], &[]).0 as i32)
        } != 0)
            && ((m.r_u32(0x4bd7b4u32) as u32) == (0x2ee6e0u32 as u32)))
        {
            {
                let __t9 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t9;
                    let __v = (m.r_u32(__t9) | 2u32);
                    m.w_u32(__a, __v);
                }
            }
        } else {
            {
                let __t10 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t10;
                    let __v = (m.r_u32(__t10) & 0xfffffffdu32);
                    m.w_u32(__a, __v);
                }
            }
        }
        {
            let __a = 0x4ec270u32;
            let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32))
                .wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32)))
            .wrapping_add(1u32)
                ^ 0x873ca9e5u32);
            m.w_u32(__a, __v);
        }
        m.w_i32(this /* classSYSTEM::m0 */, 0i32);
        m.w_u8(this.wrapping_add(9 /* classSYSTEM::m9 */), 1u8);
        {
            let __t11 = this.wrapping_add(0xc /* classSYSTEM::mC */);
            {
                let __a = __t11;
                let __v = (m.r_i32(__t11)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
        'l1: while (m.r_i32(this /* classSYSTEM::m0 */) == 0i32) {
            m.step();
        }
        sys_timer_add = ((!((m.r_u32(0x4ea198u32) & 0x80000000u32) != 0) as u8) as i32);
        {
            let __a = 0x552658u32;
            let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
        {
            let __a = 0x4be314u32;
            let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
        if (((m.r_u8(0x551402u32) as i32) == 2i32)
            && (rt::rem_u32(
                m.r_u32(this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */)),
                5u32,
            ) == 0u32))
        {
            {
                let __a = 0x552658u32;
                let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
            {
                let __a = 0x4be314u32;
                let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
        {
            let __t12 = this.wrapping_add(0x2bf8 /* classSYSTEM::m2bf8 */);
            {
                let __a = __t12;
                let __v = (m.r_i32(__t12)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
        {
            let __t13 = this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */);
            {
                let __a = __t13;
                let __v = (m.r_u32(__t13)).wrapping_add((sys_timer_add as u32));
                m.w_u32(__a, __v);
            }
        }
        {
            let __t14: u32 = this;
            {
                let _ = m.call(0x1e79d0, &[rt::sx(__t14)], &[]);
            }
        };
        {
            let __t15: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t16: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21eb10, &[rt::sx(__t15), rt::sx(__t16)], &[]);
            }
        };
        {
            let __t17 = this.wrapping_add(0xa /* classSYSTEM::mA */);
            {
                let __a = __t17;
                let __v = (((m.r_u8(__t17) as i32) ^ 1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        {
            let __t18: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t19: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21ec60, &[rt::sx(__t18), rt::sx(__t19)], &[]);
            }
        };
        {
            let __a = this.wrapping_add(0x2bfc /* classSYSTEM::m2bfc */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x7a0000i32
            } else {
                0x918000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(0x2c00 /* classSYSTEM::m2c00 */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x918000i32
            } else {
                0xa90000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
        m.w_u64((fp + 0) /* QWORD::I64 */, 0x80000u64);
        m.w_u64(((fp + 0)/* QWORD::I64 */).wrapping_add(8), 76u64);
        let _ = {
            let __t20: u32 = this;
            let __t21: u32 = (fp + 0);
            let __t22: u32 = 13u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t20), rt::sx(__t21), rt::sx(__t22)],
                &[],
            )
            .0 as u32)
        };
        {
            let __t23 = (fp + 0) /* QWORD::I64 */;
            {
                let __a = __t23;
                let __v = (m.r_u64(__t23) | 0xff00000000000000u64);
                m.w_u64(__a, __v);
            }
        }
        let _ = {
            let __t24: u32 = this;
            let __t25: u32 = (fp + 0);
            let __t26: u32 = 12u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t24), rt::sx(__t25), rt::sx(__t26)],
                &[],
            )
            .0 as u32)
        };
        {
            let __t27: u32 = this;
            {
                let _ = m.call(0x1e92d0, &[rt::sx(__t27)], &[]);
            }
        };
        {
            let __t28: u32 = 0x504cc0u32;
            {
                let _ = m.call(0x22cf50, &[rt::sx(__t28)], &[]);
            }
        };
        {
            let __t29: u32 = 0x4c3520u32;
            {
                let _ = m.call(0x13d000, &[rt::sx(__t29)], &[]);
            }
        };
        {
            let __t30: u32 = 0x4e6980u32;
            {
                let _ = m.call(0x158d10, &[rt::sx(__t30)], &[]);
            }
        };
        m.w_i32(0x10003010u32, 4i32);
        {
            let __t31: u32 = 0x4d3610u32;
            let __t32: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x14d740, &[rt::sx(__t31), rt::sx(__t32)], &[]);
            }
        };
        {
            let __t33: u32 = 0x4f07f0u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t33)], &[]);
            }
        };
        {
            let __t34: u32 = 0x4f0800u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t34)], &[]);
            }
        };
        {
            let __t35: u32 = 0x4f0810u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t35)], &[]);
            }
        };
        {
            let __t36: u32 = 0x4f0820u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t36)], &[]);
            }
        };
        {
            let __a = this.wrapping_add(0x2128 /* classSYSTEM::m2128 */);
            let __v = {
                let __t37: u32 = 128u32;
                main_loop_1e9eb0__packet_alloc(m, __t37)
            };
            m.w_u32(__a, __v);
        }
        {
            let __a = this.wrapping_add(0x212c /* classSYSTEM::m212c */);
            let __v = {
                let __t38: u32 = 32u32;
                main_loop_1e9eb0__packet_alloc(m, __t38)
            };
            m.w_u32(__a, __v);
        }
        {
            let __t39: u32 = 0x4bc400u32;
            {
                let _ = m.call(0x12dd40, &[rt::sx(__t39)], &[]);
            }
        };
        if !(({
            let __t40: u32 = 0x4bc400u32;
            (m.call(0x12c9c0, &[rt::sx(__t40)], &[]).0 as i32)
        } & 1i32)
            != 0)
        {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) | 0x2000u32);
                m.w_u32(__a, __v);
            }
        } else {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) & 0xffffdfffu32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t41: u32 = 0x4bd720u32;
            {
                let _ = m.call(0x12e230, &[rt::sx(__t41)], &[]);
            }
        };
        if !((m.r_u32(0x4ea168u32) & 0x8000000u32) != 0) {
            {
                let __t42: u32 = 0x4d3610u32;
                {
                    let _ = m.call(0x14d590, &[rt::sx(__t42)], &[]);
                }
            };
            {
                let __t43: u32 = 0x4f0830u32;
                {
                    let _ = m.call(0x218dd0, &[rt::sx(__t43)], &[]);
                }
            };
            {
                let __t44: u32 = 0x4b1c20u32;
                {
                    let _ = m.call(0x2b2400, &[rt::sx(__t44)], &[]);
                }
            };
            {
                let __t45: u32 = 0x4c3520u32;
                {
                    let _ = m.call(0x13cf90, &[rt::sx(__t45)], &[]);
                }
            };
            {
                let __t46: u32 = 0x568840u32;
                {
                    let _ = m.call(0x3e5080, &[rt::sx(__t46)], &[]);
                }
            };
            {
                let __t47: u32 = this;
                {
                    let _ = m.call(0x1e7f00, &[rt::sx(__t47)], &[]);
                }
            };
            {
                let __t48: u32 = 0x4f07f0u32;
                let __t49: u32 = 12u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t48), rt::sx(__t49)], &[]);
                }
            };
            {
                let __t50: u32 = 0x4f0810u32;
                let __t51: u32 = 5u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t50), rt::sx(__t51)], &[]);
                }
            };
            {
                let __t52: u32 = 0x4f0820u32;
                let __t53: u32 = 9u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t52), rt::sx(__t53)], &[]);
                }
            };
            pReg = m.r_u32(this.wrapping_add(0x212c /* classSYSTEM::m212c */));
            if (pReg != 0) {
                m.w_u32(pReg /* REG::mTag */, 0x80000000u32);
                m.w_u32(pReg.wrapping_add(4 /* REG::mAttr */), 0x4100047u32);
                m.w_u64(pReg.wrapping_add(8 /* REG::mData */), 0x517fdu64);
                {
                    let __t54: u32 = 0x4f0800u32;
                    let __t55: u32 = pReg;
                    let __t56: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t54), rt::sx(__t55), rt::sx(__t56)],
                            &[],
                        );
                    }
                };
                m.w_u32(pReg.wrapping_add(0x10) /* REG::mTag */, 0x80000000u32);
                m.w_u32(
                    (pReg.wrapping_add(0x10)).wrapping_add(4 /* REG::mAttr */),
                    0x4100048u32,
                );
                m.w_u64(
                    (pReg.wrapping_add(0x10)).wrapping_add(8 /* REG::mData */),
                    0x5020bu64,
                );
                {
                    let __t57: u32 = 0x4f0800u32;
                    let __t58: u32 = pReg.wrapping_add(0x10);
                    let __t59: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t57), rt::sx(__t58), rt::sx(__t59)],
                            &[],
                        );
                    }
                };
            }
            {
                let __t60: u32 = 0x4f0800u32;
                let __t61: u32 = 16u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t60), rt::sx(__t61)], &[]);
                }
            };
            {
                let __a = this.wrapping_add(0x30 /* classSYSTEM::m30 */);
                let __v = m.r_i32(this.wrapping_add(0x44 /* classSYSTEM::m44 */));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(4);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(4));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(8);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(8));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0xc);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0xc));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0x10);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0x10));
                m.w_i32(__a, __v);
            }
        }
        let _ = {
            let __t62: i32 = 0i32;
            let __t63: i32 = 0i32;
            (m.call(0x1011c8, &[__t62 as i64 as u64, __t63 as i64 as u64], &[])
                .0 as i32)
        };
    }
    m.leave(fp);
}

fn main_loop_1e9eb0__packet_alloc(m: &mut Mem<'_>, mut size: u32) -> u32 {
    let mut p: u32 = 0u32;
    let mut end: u32 = 0u32;
    p = ((m.r_u32(0x4ecd3cu32)).wrapping_add(15u32) & 0xfffffff0u32);
    end = p.wrapping_add(size);
    if (m.r_u32(0x4ecd40u32) < end) {
        return 0x0u32;
    }
    m.w_u32(0x4ecd3cu32, end);
    return (p as u32);
}

pub(super) fn run_1e9eb0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_1e9eb0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mDisplay_list) == 0x23b0);
};

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `main_loop_1e9eb0_body`: the parked call (spin wait) returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_1e9eb0_0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
let this: u32 = rt_arg(int, 0) as u32;
resume_1e9eb0_0_body(&mut Mem::with_args(g, int, float), this);
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_1e9eb0_0_body(m: &mut Mem<'_>, this: u32) {
let fp = m.enter(0x10);
#[allow(unused_assignments, unused_mut)]
let mut sys_timer_add: i32  = 0i32;
#[allow(unused_assignments, unused_mut)]
let mut pReg: u32  = 0u32;
m.reload();
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
'l1: while (m.r_i32(this /* classSYSTEM::m0 */) == 0i32) {
            m.step();
        }
sys_timer_add = ((!((m.r_u32(0x4ea198u32) & 0x80000000u32) != 0) as u8) as i32);
{
            let __a = 0x552658u32;
            let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
{
            let __a = 0x4be314u32;
            let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
if (((m.r_u8(0x551402u32) as i32) == 2i32)
            && (rt::rem_u32(
                m.r_u32(this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */)),
                5u32,
            ) == 0u32))
        {
            {
                let __a = 0x552658u32;
                let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
            {
                let __a = 0x4be314u32;
                let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
{
            let __t12 = this.wrapping_add(0x2bf8 /* classSYSTEM::m2bf8 */);
            {
                let __a = __t12;
                let __v = (m.r_i32(__t12)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
{
            let __t13 = this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */);
            {
                let __a = __t13;
                let __v = (m.r_u32(__t13)).wrapping_add((sys_timer_add as u32));
                m.w_u32(__a, __v);
            }
        }
{
            let __t14: u32 = this;
            {
                let _ = m.call(0x1e79d0, &[rt::sx(__t14)], &[]);
            }
        };
{
            let __t15: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t16: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21eb10, &[rt::sx(__t15), rt::sx(__t16)], &[]);
            }
        };
{
            let __t17 = this.wrapping_add(0xa /* classSYSTEM::mA */);
            {
                let __a = __t17;
                let __v = (((m.r_u8(__t17) as i32) ^ 1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
{
            let __t18: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t19: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21ec60, &[rt::sx(__t18), rt::sx(__t19)], &[]);
            }
        };
{
            let __a = this.wrapping_add(0x2bfc /* classSYSTEM::m2bfc */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x7a0000i32
            } else {
                0x918000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
{
            let __a = this.wrapping_add(0x2c00 /* classSYSTEM::m2c00 */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x918000i32
            } else {
                0xa90000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
m.w_u64((fp + 0) /* QWORD::I64 */, 0x80000u64);
m.w_u64(((fp + 0)/* QWORD::I64 */).wrapping_add(8), 76u64);
let _ = {
            let __t20: u32 = this;
            let __t21: u32 = (fp + 0);
            let __t22: u32 = 13u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t20), rt::sx(__t21), rt::sx(__t22)],
                &[],
            )
            .0 as u32)
        };
{
            let __t23 = (fp + 0) /* QWORD::I64 */;
            {
                let __a = __t23;
                let __v = (m.r_u64(__t23) | 0xff00000000000000u64);
                m.w_u64(__a, __v);
            }
        }
let _ = {
            let __t24: u32 = this;
            let __t25: u32 = (fp + 0);
            let __t26: u32 = 12u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t24), rt::sx(__t25), rt::sx(__t26)],
                &[],
            )
            .0 as u32)
        };
{
            let __t27: u32 = this;
            {
                let _ = m.call(0x1e92d0, &[rt::sx(__t27)], &[]);
            }
        };
{
            let __t28: u32 = 0x504cc0u32;
            {
                let _ = m.call(0x22cf50, &[rt::sx(__t28)], &[]);
            }
        };
{
            let __t29: u32 = 0x4c3520u32;
            {
                let _ = m.call(0x13d000, &[rt::sx(__t29)], &[]);
            }
        };
{
            let __t30: u32 = 0x4e6980u32;
            {
                let _ = m.call(0x158d10, &[rt::sx(__t30)], &[]);
            }
        };
m.w_i32(0x10003010u32, 4i32);
{
            let __t31: u32 = 0x4d3610u32;
            let __t32: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x14d740, &[rt::sx(__t31), rt::sx(__t32)], &[]);
            }
        };
{
            let __t33: u32 = 0x4f07f0u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t33)], &[]);
            }
        };
{
            let __t34: u32 = 0x4f0800u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t34)], &[]);
            }
        };
{
            let __t35: u32 = 0x4f0810u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t35)], &[]);
            }
        };
{
            let __t36: u32 = 0x4f0820u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t36)], &[]);
            }
        };
{
            let __a = this.wrapping_add(0x2128 /* classSYSTEM::m2128 */);
            let __v = {
                let __t37: u32 = 128u32;
                main_loop_1e9eb0__packet_alloc(m, __t37)
            };
            m.w_u32(__a, __v);
        }
{
            let __a = this.wrapping_add(0x212c /* classSYSTEM::m212c */);
            let __v = {
                let __t38: u32 = 32u32;
                main_loop_1e9eb0__packet_alloc(m, __t38)
            };
            m.w_u32(__a, __v);
        }
{
            let __t39: u32 = 0x4bc400u32;
            {
                let _ = m.call(0x12dd40, &[rt::sx(__t39)], &[]);
            }
        };
if !(({
            let __t40: u32 = 0x4bc400u32;
            (m.call(0x12c9c0, &[rt::sx(__t40)], &[]).0 as i32)
        } & 1i32)
            != 0)
        {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) | 0x2000u32);
                m.w_u32(__a, __v);
            }
        } else {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) & 0xffffdfffu32);
                m.w_u32(__a, __v);
            }
        }
{
            let __t41: u32 = 0x4bd720u32;
            {
                let _ = m.call(0x12e230, &[rt::sx(__t41)], &[]);
            }
        };
if !((m.r_u32(0x4ea168u32) & 0x8000000u32) != 0) {
            {
                let __t42: u32 = 0x4d3610u32;
                {
                    let _ = m.call(0x14d590, &[rt::sx(__t42)], &[]);
                }
            };
            {
                let __t43: u32 = 0x4f0830u32;
                {
                    let _ = m.call(0x218dd0, &[rt::sx(__t43)], &[]);
                }
            };
            {
                let __t44: u32 = 0x4b1c20u32;
                {
                    let _ = m.call(0x2b2400, &[rt::sx(__t44)], &[]);
                }
            };
            {
                let __t45: u32 = 0x4c3520u32;
                {
                    let _ = m.call(0x13cf90, &[rt::sx(__t45)], &[]);
                }
            };
            {
                let __t46: u32 = 0x568840u32;
                {
                    let _ = m.call(0x3e5080, &[rt::sx(__t46)], &[]);
                }
            };
            {
                let __t47: u32 = this;
                {
                    let _ = m.call(0x1e7f00, &[rt::sx(__t47)], &[]);
                }
            };
            {
                let __t48: u32 = 0x4f07f0u32;
                let __t49: u32 = 12u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t48), rt::sx(__t49)], &[]);
                }
            };
            {
                let __t50: u32 = 0x4f0810u32;
                let __t51: u32 = 5u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t50), rt::sx(__t51)], &[]);
                }
            };
            {
                let __t52: u32 = 0x4f0820u32;
                let __t53: u32 = 9u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t52), rt::sx(__t53)], &[]);
                }
            };
            pReg = m.r_u32(this.wrapping_add(0x212c /* classSYSTEM::m212c */));
            if (pReg != 0) {
                m.w_u32(pReg /* REG::mTag */, 0x80000000u32);
                m.w_u32(pReg.wrapping_add(4 /* REG::mAttr */), 0x4100047u32);
                m.w_u64(pReg.wrapping_add(8 /* REG::mData */), 0x517fdu64);
                {
                    let __t54: u32 = 0x4f0800u32;
                    let __t55: u32 = pReg;
                    let __t56: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t54), rt::sx(__t55), rt::sx(__t56)],
                            &[],
                        );
                    }
                };
                m.w_u32(pReg.wrapping_add(0x10) /* REG::mTag */, 0x80000000u32);
                m.w_u32(
                    (pReg.wrapping_add(0x10)).wrapping_add(4 /* REG::mAttr */),
                    0x4100048u32,
                );
                m.w_u64(
                    (pReg.wrapping_add(0x10)).wrapping_add(8 /* REG::mData */),
                    0x5020bu64,
                );
                {
                    let __t57: u32 = 0x4f0800u32;
                    let __t58: u32 = pReg.wrapping_add(0x10);
                    let __t59: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t57), rt::sx(__t58), rt::sx(__t59)],
                            &[],
                        );
                    }
                };
            }
            {
                let __t60: u32 = 0x4f0800u32;
                let __t61: u32 = 16u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t60), rt::sx(__t61)], &[]);
                }
            };
            {
                let __a = this.wrapping_add(0x30 /* classSYSTEM::m30 */);
                let __v = m.r_i32(this.wrapping_add(0x44 /* classSYSTEM::m44 */));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(4);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(4));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(8);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(8));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0xc);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0xc));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0x10);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0x10));
                m.w_i32(__a, __v);
            }
        }
let _ = {
            let __t62: i32 = 0i32;
            let __t63: i32 = 0i32;
            (m.call(0x1011c8, &[__t62 as i64 as u64, __t63 as i64 as u64], &[])
                .0 as i32)
        };
} else {
m.step();
if (({
            let __t3: u32 = 0x4bd720u32;
            let __t4: u32 = 1u32;
            (m.call(0x12e0e0, &[rt::sx(__t3), rt::sx(__t4)], &[]).0 as i32)
        } != 0i32)
            && ((m.r_u32(0x4bd774u32) as u32) == (0x144150u32 as u32)))
        {
            {
                let __t5 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t5;
                    let __v = (m.r_u32(__t5) | 1u32);
                    m.w_u32(__a, __v);
                }
            }
        } else {
            {
                let __t6 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t6;
                    let __v = (m.r_u32(__t6) & 0xfffffffeu32);
                    m.w_u32(__a, __v);
                }
            }
        }
if (({
            let __t7: u32 = 0x4bd720u32;
            let __t8: u32 = 2u32;
            (m.call(0x12e0e0, &[rt::sx(__t7), rt::sx(__t8)], &[]).0 as i32)
        } != 0)
            && ((m.r_u32(0x4bd7b4u32) as u32) == (0x2ee6e0u32 as u32)))
        {
            {
                let __t9 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t9;
                    let __v = (m.r_u32(__t9) | 2u32);
                    m.w_u32(__a, __v);
                }
            }
        } else {
            {
                let __t10 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t10;
                    let __v = (m.r_u32(__t10) & 0xfffffffdu32);
                    m.w_u32(__a, __v);
                }
            }
        }
{
            let __a = 0x4ec270u32;
            let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32))
                .wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32)))
            .wrapping_add(1u32)
                ^ 0x873ca9e5u32);
            m.w_u32(__a, __v);
        }
m.w_i32(this /* classSYSTEM::m0 */, 0i32);
m.w_u8(this.wrapping_add(9 /* classSYSTEM::m9 */), 1u8);
{
            let __t11 = this.wrapping_add(0xc /* classSYSTEM::mC */);
            {
                let __a = __t11;
                let __v = (m.r_i32(__t11)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
'l1: while (m.r_i32(this /* classSYSTEM::m0 */) == 0i32) {
            m.step();
        }
sys_timer_add = ((!((m.r_u32(0x4ea198u32) & 0x80000000u32) != 0) as u8) as i32);
{
            let __a = 0x552658u32;
            let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
{
            let __a = 0x4be314u32;
            let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
if (((m.r_u8(0x551402u32) as i32) == 2i32)
            && (rt::rem_u32(
                m.r_u32(this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */)),
                5u32,
            ) == 0u32))
        {
            {
                let __a = 0x552658u32;
                let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
            {
                let __a = 0x4be314u32;
                let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
{
            let __t12 = this.wrapping_add(0x2bf8 /* classSYSTEM::m2bf8 */);
            {
                let __a = __t12;
                let __v = (m.r_i32(__t12)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
{
            let __t13 = this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */);
            {
                let __a = __t13;
                let __v = (m.r_u32(__t13)).wrapping_add((sys_timer_add as u32));
                m.w_u32(__a, __v);
            }
        }
{
            let __t14: u32 = this;
            {
                let _ = m.call(0x1e79d0, &[rt::sx(__t14)], &[]);
            }
        };
{
            let __t15: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t16: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21eb10, &[rt::sx(__t15), rt::sx(__t16)], &[]);
            }
        };
{
            let __t17 = this.wrapping_add(0xa /* classSYSTEM::mA */);
            {
                let __a = __t17;
                let __v = (((m.r_u8(__t17) as i32) ^ 1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
{
            let __t18: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t19: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21ec60, &[rt::sx(__t18), rt::sx(__t19)], &[]);
            }
        };
{
            let __a = this.wrapping_add(0x2bfc /* classSYSTEM::m2bfc */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x7a0000i32
            } else {
                0x918000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
{
            let __a = this.wrapping_add(0x2c00 /* classSYSTEM::m2c00 */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x918000i32
            } else {
                0xa90000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
m.w_u64((fp + 0) /* QWORD::I64 */, 0x80000u64);
m.w_u64(((fp + 0)/* QWORD::I64 */).wrapping_add(8), 76u64);
let _ = {
            let __t20: u32 = this;
            let __t21: u32 = (fp + 0);
            let __t22: u32 = 13u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t20), rt::sx(__t21), rt::sx(__t22)],
                &[],
            )
            .0 as u32)
        };
{
            let __t23 = (fp + 0) /* QWORD::I64 */;
            {
                let __a = __t23;
                let __v = (m.r_u64(__t23) | 0xff00000000000000u64);
                m.w_u64(__a, __v);
            }
        }
let _ = {
            let __t24: u32 = this;
            let __t25: u32 = (fp + 0);
            let __t26: u32 = 12u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t24), rt::sx(__t25), rt::sx(__t26)],
                &[],
            )
            .0 as u32)
        };
{
            let __t27: u32 = this;
            {
                let _ = m.call(0x1e92d0, &[rt::sx(__t27)], &[]);
            }
        };
{
            let __t28: u32 = 0x504cc0u32;
            {
                let _ = m.call(0x22cf50, &[rt::sx(__t28)], &[]);
            }
        };
{
            let __t29: u32 = 0x4c3520u32;
            {
                let _ = m.call(0x13d000, &[rt::sx(__t29)], &[]);
            }
        };
{
            let __t30: u32 = 0x4e6980u32;
            {
                let _ = m.call(0x158d10, &[rt::sx(__t30)], &[]);
            }
        };
m.w_i32(0x10003010u32, 4i32);
{
            let __t31: u32 = 0x4d3610u32;
            let __t32: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x14d740, &[rt::sx(__t31), rt::sx(__t32)], &[]);
            }
        };
{
            let __t33: u32 = 0x4f07f0u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t33)], &[]);
            }
        };
{
            let __t34: u32 = 0x4f0800u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t34)], &[]);
            }
        };
{
            let __t35: u32 = 0x4f0810u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t35)], &[]);
            }
        };
{
            let __t36: u32 = 0x4f0820u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t36)], &[]);
            }
        };
{
            let __a = this.wrapping_add(0x2128 /* classSYSTEM::m2128 */);
            let __v = {
                let __t37: u32 = 128u32;
                main_loop_1e9eb0__packet_alloc(m, __t37)
            };
            m.w_u32(__a, __v);
        }
{
            let __a = this.wrapping_add(0x212c /* classSYSTEM::m212c */);
            let __v = {
                let __t38: u32 = 32u32;
                main_loop_1e9eb0__packet_alloc(m, __t38)
            };
            m.w_u32(__a, __v);
        }
{
            let __t39: u32 = 0x4bc400u32;
            {
                let _ = m.call(0x12dd40, &[rt::sx(__t39)], &[]);
            }
        };
if !(({
            let __t40: u32 = 0x4bc400u32;
            (m.call(0x12c9c0, &[rt::sx(__t40)], &[]).0 as i32)
        } & 1i32)
            != 0)
        {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) | 0x2000u32);
                m.w_u32(__a, __v);
            }
        } else {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) & 0xffffdfffu32);
                m.w_u32(__a, __v);
            }
        }
{
            let __t41: u32 = 0x4bd720u32;
            {
                let _ = m.call(0x12e230, &[rt::sx(__t41)], &[]);
            }
        };
if !((m.r_u32(0x4ea168u32) & 0x8000000u32) != 0) {
            {
                let __t42: u32 = 0x4d3610u32;
                {
                    let _ = m.call(0x14d590, &[rt::sx(__t42)], &[]);
                }
            };
            {
                let __t43: u32 = 0x4f0830u32;
                {
                    let _ = m.call(0x218dd0, &[rt::sx(__t43)], &[]);
                }
            };
            {
                let __t44: u32 = 0x4b1c20u32;
                {
                    let _ = m.call(0x2b2400, &[rt::sx(__t44)], &[]);
                }
            };
            {
                let __t45: u32 = 0x4c3520u32;
                {
                    let _ = m.call(0x13cf90, &[rt::sx(__t45)], &[]);
                }
            };
            {
                let __t46: u32 = 0x568840u32;
                {
                    let _ = m.call(0x3e5080, &[rt::sx(__t46)], &[]);
                }
            };
            {
                let __t47: u32 = this;
                {
                    let _ = m.call(0x1e7f00, &[rt::sx(__t47)], &[]);
                }
            };
            {
                let __t48: u32 = 0x4f07f0u32;
                let __t49: u32 = 12u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t48), rt::sx(__t49)], &[]);
                }
            };
            {
                let __t50: u32 = 0x4f0810u32;
                let __t51: u32 = 5u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t50), rt::sx(__t51)], &[]);
                }
            };
            {
                let __t52: u32 = 0x4f0820u32;
                let __t53: u32 = 9u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t52), rt::sx(__t53)], &[]);
                }
            };
            pReg = m.r_u32(this.wrapping_add(0x212c /* classSYSTEM::m212c */));
            if (pReg != 0) {
                m.w_u32(pReg /* REG::mTag */, 0x80000000u32);
                m.w_u32(pReg.wrapping_add(4 /* REG::mAttr */), 0x4100047u32);
                m.w_u64(pReg.wrapping_add(8 /* REG::mData */), 0x517fdu64);
                {
                    let __t54: u32 = 0x4f0800u32;
                    let __t55: u32 = pReg;
                    let __t56: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t54), rt::sx(__t55), rt::sx(__t56)],
                            &[],
                        );
                    }
                };
                m.w_u32(pReg.wrapping_add(0x10) /* REG::mTag */, 0x80000000u32);
                m.w_u32(
                    (pReg.wrapping_add(0x10)).wrapping_add(4 /* REG::mAttr */),
                    0x4100048u32,
                );
                m.w_u64(
                    (pReg.wrapping_add(0x10)).wrapping_add(8 /* REG::mData */),
                    0x5020bu64,
                );
                {
                    let __t57: u32 = 0x4f0800u32;
                    let __t58: u32 = pReg.wrapping_add(0x10);
                    let __t59: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t57), rt::sx(__t58), rt::sx(__t59)],
                            &[],
                        );
                    }
                };
            }
            {
                let __t60: u32 = 0x4f0800u32;
                let __t61: u32 = 16u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t60), rt::sx(__t61)], &[]);
                }
            };
            {
                let __a = this.wrapping_add(0x30 /* classSYSTEM::m30 */);
                let __v = m.r_i32(this.wrapping_add(0x44 /* classSYSTEM::m44 */));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(4);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(4));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(8);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(8));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0xc);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0xc));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0x10);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0x10));
                m.w_i32(__a, __v);
            }
        }
let _ = {
            let __t62: i32 = 0i32;
            let __t63: i32 = 0i32;
            (m.call(0x1011c8, &[__t62 as i64 as u64, __t63 as i64 as u64], &[])
                .0 as i32)
        };
}
}
m.leave(fp);
}

/// Resume variant of `main_loop_1e9eb0_body`: the parked call to 0x12e230 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_1e9eb0_12e230(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
let this: u32 = rt_arg(int, 0) as u32;
resume_1e9eb0_12e230_body(&mut Mem::with_args(g, int, float), this);
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_1e9eb0_12e230_body(m: &mut Mem<'_>, this: u32) {
let fp = m.enter(0x10);
#[allow(unused_assignments, unused_mut)]
let mut sys_timer_add: i32  = 0i32;
#[allow(unused_assignments, unused_mut)]
let mut pReg: u32  = 0u32;
m.reload();
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();
if !((m.r_u32(0x4ea168u32) & 0x8000000u32) != 0) {
            {
                let __t42: u32 = 0x4d3610u32;
                {
                    let _ = m.call(0x14d590, &[rt::sx(__t42)], &[]);
                }
            };
            {
                let __t43: u32 = 0x4f0830u32;
                {
                    let _ = m.call(0x218dd0, &[rt::sx(__t43)], &[]);
                }
            };
            {
                let __t44: u32 = 0x4b1c20u32;
                {
                    let _ = m.call(0x2b2400, &[rt::sx(__t44)], &[]);
                }
            };
            {
                let __t45: u32 = 0x4c3520u32;
                {
                    let _ = m.call(0x13cf90, &[rt::sx(__t45)], &[]);
                }
            };
            {
                let __t46: u32 = 0x568840u32;
                {
                    let _ = m.call(0x3e5080, &[rt::sx(__t46)], &[]);
                }
            };
            {
                let __t47: u32 = this;
                {
                    let _ = m.call(0x1e7f00, &[rt::sx(__t47)], &[]);
                }
            };
            {
                let __t48: u32 = 0x4f07f0u32;
                let __t49: u32 = 12u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t48), rt::sx(__t49)], &[]);
                }
            };
            {
                let __t50: u32 = 0x4f0810u32;
                let __t51: u32 = 5u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t50), rt::sx(__t51)], &[]);
                }
            };
            {
                let __t52: u32 = 0x4f0820u32;
                let __t53: u32 = 9u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t52), rt::sx(__t53)], &[]);
                }
            };
            pReg = m.r_u32(this.wrapping_add(0x212c /* classSYSTEM::m212c */));
            if (pReg != 0) {
                m.w_u32(pReg /* REG::mTag */, 0x80000000u32);
                m.w_u32(pReg.wrapping_add(4 /* REG::mAttr */), 0x4100047u32);
                m.w_u64(pReg.wrapping_add(8 /* REG::mData */), 0x517fdu64);
                {
                    let __t54: u32 = 0x4f0800u32;
                    let __t55: u32 = pReg;
                    let __t56: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t54), rt::sx(__t55), rt::sx(__t56)],
                            &[],
                        );
                    }
                };
                m.w_u32(pReg.wrapping_add(0x10) /* REG::mTag */, 0x80000000u32);
                m.w_u32(
                    (pReg.wrapping_add(0x10)).wrapping_add(4 /* REG::mAttr */),
                    0x4100048u32,
                );
                m.w_u64(
                    (pReg.wrapping_add(0x10)).wrapping_add(8 /* REG::mData */),
                    0x5020bu64,
                );
                {
                    let __t57: u32 = 0x4f0800u32;
                    let __t58: u32 = pReg.wrapping_add(0x10);
                    let __t59: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t57), rt::sx(__t58), rt::sx(__t59)],
                            &[],
                        );
                    }
                };
            }
            {
                let __t60: u32 = 0x4f0800u32;
                let __t61: u32 = 16u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t60), rt::sx(__t61)], &[]);
                }
            };
            {
                let __a = this.wrapping_add(0x30 /* classSYSTEM::m30 */);
                let __v = m.r_i32(this.wrapping_add(0x44 /* classSYSTEM::m44 */));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(4);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(4));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(8);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(8));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0xc);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0xc));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0x10);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0x10));
                m.w_i32(__a, __v);
            }
        }
let _ = {
            let __t62: i32 = 0i32;
            let __t63: i32 = 0i32;
            (m.call(0x1011c8, &[__t62 as i64 as u64, __t63 as i64 as u64], &[])
                .0 as i32)
        };
} else {
m.step();
if (({
            let __t3: u32 = 0x4bd720u32;
            let __t4: u32 = 1u32;
            (m.call(0x12e0e0, &[rt::sx(__t3), rt::sx(__t4)], &[]).0 as i32)
        } != 0i32)
            && ((m.r_u32(0x4bd774u32) as u32) == (0x144150u32 as u32)))
        {
            {
                let __t5 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t5;
                    let __v = (m.r_u32(__t5) | 1u32);
                    m.w_u32(__a, __v);
                }
            }
        } else {
            {
                let __t6 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t6;
                    let __v = (m.r_u32(__t6) & 0xfffffffeu32);
                    m.w_u32(__a, __v);
                }
            }
        }
if (({
            let __t7: u32 = 0x4bd720u32;
            let __t8: u32 = 2u32;
            (m.call(0x12e0e0, &[rt::sx(__t7), rt::sx(__t8)], &[]).0 as i32)
        } != 0)
            && ((m.r_u32(0x4bd7b4u32) as u32) == (0x2ee6e0u32 as u32)))
        {
            {
                let __t9 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t9;
                    let __v = (m.r_u32(__t9) | 2u32);
                    m.w_u32(__a, __v);
                }
            }
        } else {
            {
                let __t10 = this.wrapping_add(0x2bf0 /* classSYSTEM::m2bf0 */);
                {
                    let __a = __t10;
                    let __v = (m.r_u32(__t10) & 0xfffffffdu32);
                    m.w_u32(__a, __v);
                }
            }
        }
{
            let __a = 0x4ec270u32;
            let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32))
                .wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32)))
            .wrapping_add(1u32)
                ^ 0x873ca9e5u32);
            m.w_u32(__a, __v);
        }
m.w_i32(this /* classSYSTEM::m0 */, 0i32);
m.w_u8(this.wrapping_add(9 /* classSYSTEM::m9 */), 1u8);
{
            let __t11 = this.wrapping_add(0xc /* classSYSTEM::mC */);
            {
                let __a = __t11;
                let __v = (m.r_i32(__t11)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
'l1: while (m.r_i32(this /* classSYSTEM::m0 */) == 0i32) {
            m.step();
        }
sys_timer_add = ((!((m.r_u32(0x4ea198u32) & 0x80000000u32) != 0) as u8) as i32);
{
            let __a = 0x552658u32;
            let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
{
            let __a = 0x4be314u32;
            let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
            m.w_i32(__a, __v);
        }
if (((m.r_u8(0x551402u32) as i32) == 2i32)
            && (rt::rem_u32(
                m.r_u32(this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */)),
                5u32,
            ) == 0u32))
        {
            {
                let __a = 0x552658u32;
                let __v = (m.r_i32(0x552658u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
            {
                let __a = 0x4be314u32;
                let __v = (m.r_i32(0x4be314u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
{
            let __t12 = this.wrapping_add(0x2bf8 /* classSYSTEM::m2bf8 */);
            {
                let __a = __t12;
                let __v = (m.r_i32(__t12)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
{
            let __t13 = this.wrapping_add(0x2bf4 /* classSYSTEM::m2bf4 */);
            {
                let __a = __t13;
                let __v = (m.r_u32(__t13)).wrapping_add((sys_timer_add as u32));
                m.w_u32(__a, __v);
            }
        }
{
            let __t14: u32 = this;
            {
                let _ = m.call(0x1e79d0, &[rt::sx(__t14)], &[]);
            }
        };
{
            let __t15: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t16: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21eb10, &[rt::sx(__t15), rt::sx(__t16)], &[]);
            }
        };
{
            let __t17 = this.wrapping_add(0xa /* classSYSTEM::mA */);
            {
                let __a = __t17;
                let __v = (((m.r_u8(__t17) as i32) ^ 1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
{
            let __t18: u32 = this.wrapping_add(off!(classSYSTEM, mDisplay_list));
            let __t19: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x21ec60, &[rt::sx(__t18), rt::sx(__t19)], &[]);
            }
        };
{
            let __a = this.wrapping_add(0x2bfc /* classSYSTEM::m2bfc */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x7a0000i32
            } else {
                0x918000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
{
            let __a = this.wrapping_add(0x2c00 /* classSYSTEM::m2c00 */);
            let __v = ((if (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) != 0) {
                0x918000i32
            } else {
                0xa90000i32
            }) as u32);
            m.w_u32(__a, __v);
        }
m.w_u64((fp + 0) /* QWORD::I64 */, 0x80000u64);
m.w_u64(((fp + 0)/* QWORD::I64 */).wrapping_add(8), 76u64);
let _ = {
            let __t20: u32 = this;
            let __t21: u32 = (fp + 0);
            let __t22: u32 = 13u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t20), rt::sx(__t21), rt::sx(__t22)],
                &[],
            )
            .0 as u32)
        };
{
            let __t23 = (fp + 0) /* QWORD::I64 */;
            {
                let __a = __t23;
                let __v = (m.r_u64(__t23) | 0xff00000000000000u64);
                m.w_u64(__a, __v);
            }
        }
let _ = {
            let __t24: u32 = this;
            let __t25: u32 = (fp + 0);
            let __t26: u32 = 12u32;
            (m.call(
                0x1e8b40,
                &[rt::sx(__t24), rt::sx(__t25), rt::sx(__t26)],
                &[],
            )
            .0 as u32)
        };
{
            let __t27: u32 = this;
            {
                let _ = m.call(0x1e92d0, &[rt::sx(__t27)], &[]);
            }
        };
{
            let __t28: u32 = 0x504cc0u32;
            {
                let _ = m.call(0x22cf50, &[rt::sx(__t28)], &[]);
            }
        };
{
            let __t29: u32 = 0x4c3520u32;
            {
                let _ = m.call(0x13d000, &[rt::sx(__t29)], &[]);
            }
        };
{
            let __t30: u32 = 0x4e6980u32;
            {
                let _ = m.call(0x158d10, &[rt::sx(__t30)], &[]);
            }
        };
m.w_i32(0x10003010u32, 4i32);
{
            let __t31: u32 = 0x4d3610u32;
            let __t32: u32 = (m.r_u8(this.wrapping_add(0xa /* classSYSTEM::mA */)) as u32);
            {
                let _ = m.call(0x14d740, &[rt::sx(__t31), rt::sx(__t32)], &[]);
            }
        };
{
            let __t33: u32 = 0x4f07f0u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t33)], &[]);
            }
        };
{
            let __t34: u32 = 0x4f0800u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t34)], &[]);
            }
        };
{
            let __t35: u32 = 0x4f0810u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t35)], &[]);
            }
        };
{
            let __t36: u32 = 0x4f0820u32;
            {
                let _ = m.call(0x137930, &[rt::sx(__t36)], &[]);
            }
        };
{
            let __a = this.wrapping_add(0x2128 /* classSYSTEM::m2128 */);
            let __v = {
                let __t37: u32 = 128u32;
                main_loop_1e9eb0__packet_alloc(m, __t37)
            };
            m.w_u32(__a, __v);
        }
{
            let __a = this.wrapping_add(0x212c /* classSYSTEM::m212c */);
            let __v = {
                let __t38: u32 = 32u32;
                main_loop_1e9eb0__packet_alloc(m, __t38)
            };
            m.w_u32(__a, __v);
        }
{
            let __t39: u32 = 0x4bc400u32;
            {
                let _ = m.call(0x12dd40, &[rt::sx(__t39)], &[]);
            }
        };
if !(({
            let __t40: u32 = 0x4bc400u32;
            (m.call(0x12c9c0, &[rt::sx(__t40)], &[]).0 as i32)
        } & 1i32)
            != 0)
        {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) | 0x2000u32);
                m.w_u32(__a, __v);
            }
        } else {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) & 0xffffdfffu32);
                m.w_u32(__a, __v);
            }
        }
{
            let __t41: u32 = 0x4bd720u32;
            {
                let _ = m.call(0x12e230, &[rt::sx(__t41)], &[]);
            }
        };
if !((m.r_u32(0x4ea168u32) & 0x8000000u32) != 0) {
            {
                let __t42: u32 = 0x4d3610u32;
                {
                    let _ = m.call(0x14d590, &[rt::sx(__t42)], &[]);
                }
            };
            {
                let __t43: u32 = 0x4f0830u32;
                {
                    let _ = m.call(0x218dd0, &[rt::sx(__t43)], &[]);
                }
            };
            {
                let __t44: u32 = 0x4b1c20u32;
                {
                    let _ = m.call(0x2b2400, &[rt::sx(__t44)], &[]);
                }
            };
            {
                let __t45: u32 = 0x4c3520u32;
                {
                    let _ = m.call(0x13cf90, &[rt::sx(__t45)], &[]);
                }
            };
            {
                let __t46: u32 = 0x568840u32;
                {
                    let _ = m.call(0x3e5080, &[rt::sx(__t46)], &[]);
                }
            };
            {
                let __t47: u32 = this;
                {
                    let _ = m.call(0x1e7f00, &[rt::sx(__t47)], &[]);
                }
            };
            {
                let __t48: u32 = 0x4f07f0u32;
                let __t49: u32 = 12u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t48), rt::sx(__t49)], &[]);
                }
            };
            {
                let __t50: u32 = 0x4f0810u32;
                let __t51: u32 = 5u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t50), rt::sx(__t51)], &[]);
                }
            };
            {
                let __t52: u32 = 0x4f0820u32;
                let __t53: u32 = 9u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t52), rt::sx(__t53)], &[]);
                }
            };
            pReg = m.r_u32(this.wrapping_add(0x212c /* classSYSTEM::m212c */));
            if (pReg != 0) {
                m.w_u32(pReg /* REG::mTag */, 0x80000000u32);
                m.w_u32(pReg.wrapping_add(4 /* REG::mAttr */), 0x4100047u32);
                m.w_u64(pReg.wrapping_add(8 /* REG::mData */), 0x517fdu64);
                {
                    let __t54: u32 = 0x4f0800u32;
                    let __t55: u32 = pReg;
                    let __t56: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t54), rt::sx(__t55), rt::sx(__t56)],
                            &[],
                        );
                    }
                };
                m.w_u32(pReg.wrapping_add(0x10) /* REG::mTag */, 0x80000000u32);
                m.w_u32(
                    (pReg.wrapping_add(0x10)).wrapping_add(4 /* REG::mAttr */),
                    0x4100048u32,
                );
                m.w_u64(
                    (pReg.wrapping_add(0x10)).wrapping_add(8 /* REG::mData */),
                    0x5020bu64,
                );
                {
                    let __t57: u32 = 0x4f0800u32;
                    let __t58: u32 = pReg.wrapping_add(0x10);
                    let __t59: u32 = 0u32;
                    {
                        let _ = m.call(
                            0x1378e0,
                            &[rt::sx(__t57), rt::sx(__t58), rt::sx(__t59)],
                            &[],
                        );
                    }
                };
            }
            {
                let __t60: u32 = 0x4f0800u32;
                let __t61: u32 = 16u32;
                {
                    let _ = m.call(0x137850, &[rt::sx(__t60), rt::sx(__t61)], &[]);
                }
            };
            {
                let __a = this.wrapping_add(0x30 /* classSYSTEM::m30 */);
                let __v = m.r_i32(this.wrapping_add(0x44 /* classSYSTEM::m44 */));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(4);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(4));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(8);
                let __v = m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(8));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0xc);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0xc));
                m.w_i32(__a, __v);
            }
            {
                let __a = (this.wrapping_add(0x30 /* classSYSTEM::m30 */)).wrapping_add(0x10);
                let __v =
                    m.r_i32((this.wrapping_add(0x44 /* classSYSTEM::m44 */)).wrapping_add(0x10));
                m.w_i32(__a, __v);
            }
        }
let _ = {
            let __t62: i32 = 0i32;
            let __t63: i32 = 0i32;
            (m.call(0x1011c8, &[__t62 as i64 as u64, __t63 as i64 as u64], &[])
                .0 as i32)
        };
}
}
m.leave(fp);
}
// ---- end of resume variants ----
