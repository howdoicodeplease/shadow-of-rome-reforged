//! Draft translations of `c_water` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classWATER_SURFACE::param_update` at `0x306570` (248 bytes), from `c_water/306570_param_update.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn param_update_306570(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    param_update_306570_body(&mut m, this)
}

fn param_update_306570_body(m: &mut Mem<'_>, this: u32) {
    let mut change: i32 = 0i32;
    let mut n: u32 = 0u32;
    change = 0i32;
    {
        let __t1 = this.wrapping_add(0x28 /* classWATER_SURFACE::mDiv_x */);
        {
            let __a = __t1;
            let __v = (((m.r_u16(__t1) as i32) & 0x7fci32) as u16);
            m.w_u16(__a, __v);
        }
    }
    {
        let __a = this.wrapping_add(3 /* classWATER_SURFACE::mLayer */);
        let __v = ((if ((if ((m.r_i8(this.wrapping_add(3 /* classWATER_SURFACE::mLayer */)) as i32)
            > 1i32)
        {
            (m.r_i8(this.wrapping_add(3 /* classWATER_SURFACE::mLayer */)) as i32)
        } else {
            1i32
        }) > 4i32)
        {
            4i32
        } else {
            (if ((m.r_i8(this.wrapping_add(3 /* classWATER_SURFACE::mLayer */)) as i32) > 1i32) {
                (m.r_i8(this.wrapping_add(3 /* classWATER_SURFACE::mLayer */)) as i32)
            } else {
                1i32
            })
        }) as i8);
        m.w_i8(__a, __v);
    }
    if (m.r_u32(this.wrapping_add(0x234 /* classWATER_SURFACE::mOld_div_x */))
        != (m.r_u16(this.wrapping_add(0x28 /* classWATER_SURFACE::mDiv_x */)) as u32))
    {
        change = 1i32;
    }
    if (m.r_u32(this.wrapping_add(0x238 /* classWATER_SURFACE::mOld_div_z */))
        != (m.r_u16(this.wrapping_add(0x2a /* classWATER_SURFACE::mDiv_z */)) as u32))
    {
        change = 1i32;
    }
    n = 0u32;
    'l0: loop {
        m.step();
        if !(n < 4u32) {
            break;
        }
        if ((m.r_u32(
            (this.wrapping_add(0x288 /* classWATER_SURFACE::mpTex */))
                .wrapping_add(n.wrapping_mul(4)),
        ) as u32)
            == 0u32)
        {
            break 'l0;
        }
        n = n.wrapping_add(1u32);
    }
    if (n != (m.r_i8(this.wrapping_add(3 /* classWATER_SURFACE::mLayer */)) as u32)) {
        change = 1i32;
    }
    if ((change != 0)
        && ({
            let __t2: u32 = this;
            (m.call(0x307300, &[rt::sx(__t2)], &[]).0 as i32)
        } != 0))
    {
        {
            let __t3: u32 = this;
            {
                let _ = m.call(0x306ae0, &[rt::sx(__t3)], &[]);
            }
        };
    }
}

pub(super) fn run_306570(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        param_update_306570_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classWATER_SURFACE::init` at `0x306980` (344 bytes), from `c_water/306980_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_306980(g: &mut dyn Guest, this: u32) -> u32 {
    let mut m = Mem::new(g);
    init_306980_body(&mut m, this)
}

fn init_306980_body(m: &mut Mem<'_>, this: u32) -> u32 {
    let mut i: u32 = 0u32;
    let mut pParam: u32 = 0u32;
    m.w_u8(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, disp_lv)),
        10u8,
    );
    m.w_u8(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, pri)),
        128u8,
    );
    m.w_u8(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, active)),
        1u8,
    );
    m.w_i8(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, path_num)),
        1i8,
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, min_pos_x)),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, min_pos_z)),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, max_pos_x)),
        Ps2F32::from_bits(0x44000000), /* 512.0 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, max_pos_z)),
        Ps2F32::from_bits(0x44000000), /* 512.0 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, height)),
        Ps2F32::from_bits(0x42480000), /* 50.0 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, influence)),
        Ps2F32::from_bits(0x3e4ccccd), /* 0.2 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, min_height)),
        Ps2F32::from_bits(0xc2800000), /* -64.0 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, max_height)),
        Ps2F32::from_bits(0x42800000), /* 64.0 */
    );
    m.w_f32(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, decline_rate)),
        Ps2F32::from_bits(0x3f7f7cee), /* 0.998 */
    );
    m.w_u16(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, x_div_num)),
        16u16,
    );
    m.w_u16(
        (this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, z_div_num)),
        16u16,
    );
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 4u32) {
            break;
        }
        pParam = ((this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl)))
            .wrapping_add(off!(WATER_DEFINE, param)))
        .wrapping_add(i.wrapping_mul(0x80));
        let _ = {
            let __t1: u32 = pParam;
            let __t2: i32 = 0i32;
            let __t3: u32 = 0x80u32;
            (m.call(
                0x125d58,
                &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
                &[],
            )
            .0 as u32)
        };
        m.w_u8(pParam /* WATER_PARAM::active */, 1u8);
        {
            let __t4: u32 = this;
            let __t5: u32 = i;
            {
                let _ = m.call(0x306670, &[rt::sx(__t4), rt::sx(__t5)], &[]);
            }
        };
        m.w_u32(
            (this.wrapping_add(off!(classWATER_SURFACE, mpColor))).wrapping_add(i.wrapping_mul(4)),
            0x0u32,
        );
        m.w_u32(
            (this.wrapping_add(off!(classWATER_SURFACE, mpTag_draw)))
                .wrapping_add(i.wrapping_mul(4)),
            0x0u32,
        );
        m.w_u32(
            ((this.wrapping_add(off!(classWATER_SURFACE, mpTag_draw))).wrapping_add(0x10))
                .wrapping_add(i.wrapping_mul(4)),
            0x0u32,
        );
        i = i.wrapping_add(1u32);
    }
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpTag_buffer)),
        0x0u32,
    );
    m.w_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth)), 0u32);
    m.w_u32(this.wrapping_add(off!(classWATER_SURFACE, mHeight)), 0u32);
    m.w_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_x)), 0u32);
    m.w_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_y)), 0u32);
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpSpeed_buf)),
        0x0u32,
    );
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpHeight_buf)),
        0x0u32,
    );
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpDiff_x_buf)),
        0x0u32,
    );
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpDiff_z_buf)),
        0x0u32,
    );
    m.w_u32(
        (this.wrapping_add(off!(classWATER_SURFACE, mpSpeed_buf))).wrapping_add(4),
        0x0u32,
    );
    m.w_u32(
        (this.wrapping_add(off!(classWATER_SURFACE, mpHeight_buf))).wrapping_add(4),
        0x0u32,
    );
    m.w_u32(
        (this.wrapping_add(off!(classWATER_SURFACE, mpDiff_x_buf))).wrapping_add(4),
        0x0u32,
    );
    m.w_u32(
        (this.wrapping_add(off!(classWATER_SURFACE, mpDiff_z_buf))).wrapping_add(4),
        0x0u32,
    );
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mPause_flg)),
        0u32,
    );
    m.w_u32(this.wrapping_add(off!(classWATER_SURFACE, mDisp_flg)), 1u32);
    m.w_u32(this.wrapping_add(off!(classWATER_SURFACE, mCount)), 0u32);
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpVertex)),
        0x0u32,
    );
    {
        let __t6: u32 = this;
        {
            let _ = m.call(0x306570, &[rt::sx(__t6)], &[]);
        }
    };
    m.w_u32(this.wrapping_add(off!(classWATER_SURFACE, mBe_flg)), 1u32);
    return 1u32;
}

pub(super) fn run_306980(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(init_306980_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, active) == 0x2);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, decline_rate) == 0x24);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, disp_lv) == 0x0);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, height) == 0x14);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, influence) == 0x18);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, max_height) == 0x20);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, max_pos_x) == 0xc);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, max_pos_z) == 0x10);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, min_height) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, min_pos_x) == 0x4);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, min_pos_z) == 0x8);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, param) == 0x30);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, path_num) == 0x3);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, pri) == 0x1);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, x_div_num) == 0x28);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, z_div_num) == 0x2a);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mBe_flg) == 0x230);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mCount) == 0x280);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mDefine_tbl) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mDisp_flg) == 0x27c);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mHeight) == 0x238);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mPause_flg) == 0x278);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mSize_x) == 0x23c);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mSize_y) == 0x240);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mWidth) == 0x234);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpColor) == 0x268);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpDiff_x_buf) == 0x254);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpDiff_z_buf) == 0x25c);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpHeight_buf) == 0x24c);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpSpeed_buf) == 0x244);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpTag_buffer) == 0x284);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpTag_draw) == 0x288);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpVertex) == 0x264);
};

/// `classWATER_SURFACE::make_draw_tag` at `0x306ae0` (2072 bytes), from `c_water/306ae0_make_draw_tag.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn make_draw_tag_306ae0(g: &mut dyn Guest, this: u32) -> u32 {
    let mut m = Mem::new(g);
    make_draw_tag_306ae0_body(&mut m, this)
}

fn make_draw_tag_306ae0_body(m: &mut Mem<'_>, this: u32) -> u32 {
    let fp = m.enter(0x30);
    let mut pDefine: u32 = 0u32;
    let mut p: u32 = 0u32;
    let mut pPacket: u32 = 0u32;
    let mut x: i32 = 0i32;
    let mut y: i32 = 0i32;
    let mut memory_size: i32 = 0i32;
    let mut wb_id: u32 = 0u32;
    let mut path: i32 = 0i32;
    let mut use_size: i32 = 0i32;
    let mut pTag: u32 = 0u32;
    let mut pHeap: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut n: u32 = 0u32;
    pDefine = this.wrapping_add(off!(classWATER_SURFACE, mDefine_tbl));
    {
        let __t1: u32 = m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mpTag_buffer)));
        make_draw_tag_306ae0__water_free(m, __t1)
    };
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpTag_buffer)),
        0x0u32,
    );
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 4i32) {
            break;
        }
        m.w_u32(
            (this.wrapping_add(0x288 /* classWATER_SURFACE::mpPacket */))
                .wrapping_add((i as u32).wrapping_mul(4)),
            0x0u32,
        );
        m.w_u32(
            ((this.wrapping_add(0x288 /* classWATER_SURFACE::mpPacket */)).wrapping_add(0x10))
                .wrapping_add((i as u32).wrapping_mul(4)),
            0x0u32,
        );
        i = i.wrapping_add(1i32);
    }
    p = (fp + 0);
    pHeap = 0x4bd6c0u32;
    memory_size = ({
        let __t2: u32 = pHeap;
        (m.call(0x12c530, &[rt::sx(__t2)], &[]).0 as i32)
    })
    .wrapping_sub(80i32);
    if (memory_size <= 0i32) {
        {
            let __r = 0u32;
            m.leave(fp);
            return __r;
        }
    }
    pTag = {
        let __t3: u32 = (memory_size as u32);
        make_draw_tag_306ae0__water_malloc(m, __t3)
    };
    if !(pTag != 0) {
        let _ = {
            let __t4: u32 = this;
            (m.call(0x306810, &[rt::sx(__t4)], &[]).0 as u32)
        };
        {
            let __r = 0u32;
            m.leave(fp);
            return __r;
        }
    }
    m.w_u32(
        this.wrapping_add(off!(classWATER_SURFACE, mpTag_buffer)),
        pTag,
    );
    pPacket = pTag;
    {
        let __t5: u32 = 0x4a0db0u32;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t5)], &[]);
        }
    };
    {
        let __t6: u32 = 0x4a0e00u32;
        let __t7: u32 = this;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t6), rt::sx(__t7)], &[]);
        }
    };
    {
        let __t8: u32 = 0x4a0db0u32;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t8)], &[]);
        }
    };
    wb_id = 0u32;
    'l0: loop {
        m.step();
        if !(wb_id < 2u32) {
            break;
        }
        path = 0i32;
        'l1: loop {
            m.step();
            if !(path < (m.r_i8(pDefine.wrapping_add(off!(WATER_DEFINE, path_num))) as i32)) {
                break;
            }
            m.w_u32(
                ((this.wrapping_add(0x288 /* classWATER_SURFACE::mpPacket */))
                    .wrapping_add(wb_id.wrapping_mul(0x10)))
                .wrapping_add((path as u32).wrapping_mul(4)),
                pPacket,
            );
            {
                let __t9: u32 = p;
                let __t10: u32 = pPacket;
                {
                    let _ = m.call(0x1026b0, &[rt::sx(__t9), rt::sx(__t10)], &[]);
                }
            };
            {
                let __t11: u32 = p;
                {
                    let _ = m.call(0x1026c0, &[rt::sx(__t11)], &[]);
                }
            };
            {
                let __t12: u32 = p;
                let __t13: u32 = 0u32;
                {
                    let _ = m.call(0x102728, &[rt::sx(__t12), rt::sx(__t13)], &[]);
                }
            };
            y = 0i32;
            'l2: loop {
                m.step();
                if !((y as u32)
                    < (m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mHeight))))
                        .wrapping_sub(1u32))
                {
                    break;
                }
                x = 0i32;
                'l3: loop {
                    m.step();
                    if !((x as u32) < m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth))))
                    {
                        break;
                    }
                    n = (if ((m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth))))
                        .wrapping_sub((x as u32))
                        < 20u32)
                    {
                        (m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth))))
                            .wrapping_sub((x as u32))
                    } else {
                        20u32
                    });
                    {
                        let __t14: u32 = p;
                        let __t15: i32 = 0xc000i32;
                        let __t16: i32 = 108i32;
                        let __t17: i32 = 4i32;
                        let __t18: i32 = 4i32;
                        {
                            let _ = m.call(
                                0x1029a8,
                                &[
                                    rt::sx(__t14),
                                    __t15 as i64 as u64,
                                    __t16 as i64 as u64,
                                    __t17 as i64 as u64,
                                    __t18 as i64 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __a = (fp + 0x20) /* sceGifTag::NLOOP */;
                        let __v = ((n.wrapping_mul(2u32) as u64) as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0x7fffu64 << 0)) | ((__v & 0x7fffu64) << 0));
                    }
                    {
                        let __a = (fp + 0x20) /* sceGifTag::EOP */;
                        let __v = (1u64 as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0x1u64 << 15)) | ((__v & 0x1u64) << 15));
                    }
                    {
                        let __a = (fp + 0x20) /* sceGifTag::PRE */;
                        let __v = (0u64 as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0x1u64 << 46)) | ((__v & 0x1u64) << 46));
                    }
                    {
                        let __a = (fp + 0x20) /* sceGifTag::FLG */;
                        let __v = (0u64 as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0x3u64 << 58)) | ((__v & 0x3u64) << 58));
                    }
                    {
                        let __a = (fp + 0x20) /* sceGifTag::NREG */;
                        let __v = (3u64 as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0xfu64 << 60)) | ((__v & 0xfu64) << 60));
                    }
                    {
                        let __a = (fp + 0x20).wrapping_add(8 /* sceGifTag::REGS0 */);
                        let __v = (2u64 as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0xfu64 << 0)) | ((__v & 0xfu64) << 0));
                    }
                    {
                        let __a = (fp + 0x20).wrapping_add(8 /* sceGifTag::REGS1 */);
                        let __v = (1u64 as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0xfu64 << 4)) | ((__v & 0xfu64) << 4));
                    }
                    {
                        let __a = (fp + 0x20).wrapping_add(8 /* sceGifTag::REGS2 */);
                        let __v = (4u64 as u64);
                        let __o = m.r_u64(__a);
                        m.w_u64(__a, (__o & !(0xfu64 << 8)) | ((__v & 0xfu64) << 8));
                    }
                    {
                        let __t19: u32 = p;
                        let __t20: u128 = m.r_u128((fp + 0x20));
                        {
                            let _ = m.call(0x102c98, &[rt::sx(__t19), __t20 as u64, (__t20 >> 64) as u64], &[]);
                        }
                    };
                    {
                        let __t21: u32 = p;
                        {
                            let _ = m.call(0x102a38, &[rt::sx(__t21)], &[]);
                        }
                    };
                    {
                        let __t22: u32 = p;
                        let __t23: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpColor)))
                                .wrapping_add((path as u32).wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            ((x as u32).wrapping_add((y as u32).wrapping_mul(
                                m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth))),
                            )))
                            .wrapping_mul(4),
                        );
                        let __t24: u32 = n.wrapping_shr(2u32);
                        let __t25: u32 = 0x1000106u32;
                        let __t26: u32 = (0x6e00c002u32 | n.wrapping_shl(16u32));
                        let __t27: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t22),
                                    rt::sx(__t23),
                                    rt::sx(__t24),
                                    rt::sx(__t25),
                                    rt::sx(__t26),
                                    rt::sx(__t27),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t28: u32 = p;
                        let __t29: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpColor)))
                                .wrapping_add((path as u32).wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            ((x as u32).wrapping_add((y.wrapping_add(1i32) as u32).wrapping_mul(
                                m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth))),
                            )))
                            .wrapping_mul(4),
                        );
                        let __t30: u32 = n.wrapping_shr(2u32);
                        let __t31: u32 = 0x1000106u32;
                        let __t32: u32 = (0x6e00c005u32 | n.wrapping_shl(16u32));
                        let __t33: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t28),
                                    rt::sx(__t29),
                                    rt::sx(__t30),
                                    rt::sx(__t31),
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t34: u32 = p;
                        let __t35: u32 = (m
                            .r_u32(this.wrapping_add(off!(classWATER_SURFACE, mpVertex))))
                        .wrapping_add(
                            ((x as u32).wrapping_add((y as u32).wrapping_mul(
                                m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth))),
                            )))
                            .wrapping_mul(8),
                        );
                        let __t36: u32 = n.wrapping_shr(1u32);
                        let __t37: u32 = 0x1000106u32;
                        let __t38: u32 = (0x6d00c001u32 | n.wrapping_shl(16u32));
                        let __t39: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t34),
                                    rt::sx(__t35),
                                    rt::sx(__t36),
                                    rt::sx(__t37),
                                    rt::sx(__t38),
                                    rt::sx(__t39),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t40: u32 = p;
                        let __t41: u32 = (m
                            .r_u32(this.wrapping_add(off!(classWATER_SURFACE, mpVertex))))
                        .wrapping_add(
                            ((x as u32).wrapping_add((y.wrapping_add(1i32) as u32).wrapping_mul(
                                m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mWidth))),
                            )))
                            .wrapping_mul(8),
                        );
                        let __t42: u32 = n.wrapping_shr(1u32);
                        let __t43: u32 = 0x1000106u32;
                        let __t44: u32 = (0x6d00c004u32 | n.wrapping_shl(16u32));
                        let __t45: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t40),
                                    rt::sx(__t41),
                                    rt::sx(__t42),
                                    rt::sx(__t43),
                                    rt::sx(__t44),
                                    rt::sx(__t45),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t46: u32 = p;
                        let __t47: u32 = 0u32;
                        {
                            let _ = m.call(0x102728, &[rt::sx(__t46), rt::sx(__t47)], &[]);
                        }
                    };
                    {
                        let __t48: u32 = p;
                        let __t49: u32 = 0x20000000u32;
                        {
                            let _ = m.call(0x102c68, &[rt::sx(__t48), rt::sx(__t49)], &[]);
                        }
                    };
                    {
                        let __t50: u32 = p;
                        let __t51: u32 = 0xf3f3f3f3u32;
                        {
                            let _ = m.call(0x102c80, &[rt::sx(__t50), rt::sx(__t51)], &[]);
                        }
                    };
                    {
                        let __t52: u32 = p;
                        let __t53: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpHeight_buf)))
                                .wrapping_add(wb_id.wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            (((x as u32).wrapping_add(
                                (y.wrapping_add(1i32) as u32).wrapping_mul(
                                    m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_x))),
                                ),
                            ))
                            .wrapping_add(4u32))
                            .wrapping_mul(4),
                        );
                        let __t54: u32 = n.wrapping_shr(2u32);
                        let __t55: u32 = 0x1000106u32;
                        let __t56: u32 = (0x7000c001u32 | n.wrapping_shl(16u32));
                        let __t57: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t52),
                                    rt::sx(__t53),
                                    rt::sx(__t54),
                                    rt::sx(__t55),
                                    rt::sx(__t56),
                                    rt::sx(__t57),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t58: u32 = p;
                        let __t59: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpHeight_buf)))
                                .wrapping_add(wb_id.wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            (((x as u32).wrapping_add(
                                (y.wrapping_add(2i32) as u32).wrapping_mul(
                                    m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_x))),
                                ),
                            ))
                            .wrapping_add(4u32))
                            .wrapping_mul(4),
                        );
                        let __t60: u32 = n.wrapping_shr(2u32);
                        let __t61: u32 = 0x1000106u32;
                        let __t62: u32 = (0x7000c004u32 | n.wrapping_shl(16u32));
                        let __t63: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t58),
                                    rt::sx(__t59),
                                    rt::sx(__t60),
                                    rt::sx(__t61),
                                    rt::sx(__t62),
                                    rt::sx(__t63),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t64: u32 = p;
                        let __t65: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpDiff_z_buf)))
                                .wrapping_add(wb_id.wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            (((x as u32).wrapping_add(
                                (y.wrapping_add(1i32) as u32).wrapping_mul(
                                    m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_x))),
                                ),
                            ))
                            .wrapping_add(4u32))
                            .wrapping_mul(4),
                        );
                        let __t66: u32 = n.wrapping_shr(2u32);
                        let __t67: u32 = 0x1000106u32;
                        let __t68: u32 = (0x7000c003u32 | n.wrapping_shl(16u32));
                        let __t69: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t64),
                                    rt::sx(__t65),
                                    rt::sx(__t66),
                                    rt::sx(__t67),
                                    rt::sx(__t68),
                                    rt::sx(__t69),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t70: u32 = p;
                        let __t71: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpDiff_z_buf)))
                                .wrapping_add(wb_id.wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            (((x as u32).wrapping_add(
                                (y.wrapping_add(2i32) as u32).wrapping_mul(
                                    m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_x))),
                                ),
                            ))
                            .wrapping_add(4u32))
                            .wrapping_mul(4),
                        );
                        let __t72: u32 = n.wrapping_shr(2u32);
                        let __t73: u32 = 0x1000106u32;
                        let __t74: u32 = (0x7000c006u32 | n.wrapping_shl(16u32));
                        let __t75: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t70),
                                    rt::sx(__t71),
                                    rt::sx(__t72),
                                    rt::sx(__t73),
                                    rt::sx(__t74),
                                    rt::sx(__t75),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t76: u32 = p;
                        let __t77: u32 = 0u32;
                        {
                            let _ = m.call(0x102728, &[rt::sx(__t76), rt::sx(__t77)], &[]);
                        }
                    };
                    {
                        let __t78: u32 = p;
                        let __t79: u32 = 0x20000000u32;
                        {
                            let _ = m.call(0x102c68, &[rt::sx(__t78), rt::sx(__t79)], &[]);
                        }
                    };
                    {
                        let __t80: u32 = p;
                        let __t81: u32 = 0xfcfcfcfcu32;
                        {
                            let _ = m.call(0x102c80, &[rt::sx(__t80), rt::sx(__t81)], &[]);
                        }
                    };
                    {
                        let __t82: u32 = p;
                        let __t83: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpDiff_x_buf)))
                                .wrapping_add(wb_id.wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            (((x as u32).wrapping_add(
                                (y.wrapping_add(1i32) as u32).wrapping_mul(
                                    m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_x))),
                                ),
                            ))
                            .wrapping_add(4u32))
                            .wrapping_mul(4),
                        );
                        let __t84: u32 = n.wrapping_shr(2u32);
                        let __t85: u32 = 0x1000106u32;
                        let __t86: u32 = (0x7000c003u32 | n.wrapping_shl(16u32));
                        let __t87: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t82),
                                    rt::sx(__t83),
                                    rt::sx(__t84),
                                    rt::sx(__t85),
                                    rt::sx(__t86),
                                    rt::sx(__t87),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t88: u32 = p;
                        let __t89: u32 = (m.r_u32(
                            (this.wrapping_add(off!(classWATER_SURFACE, mpDiff_x_buf)))
                                .wrapping_add(wb_id.wrapping_mul(4)),
                        ))
                        .wrapping_add(
                            (((x as u32).wrapping_add(
                                (y.wrapping_add(2i32) as u32).wrapping_mul(
                                    m.r_u32(this.wrapping_add(off!(classWATER_SURFACE, mSize_x))),
                                ),
                            ))
                            .wrapping_add(4u32))
                            .wrapping_mul(4),
                        );
                        let __t90: u32 = n.wrapping_shr(2u32);
                        let __t91: u32 = 0x1000106u32;
                        let __t92: u32 = (0x7000c006u32 | n.wrapping_shl(16u32));
                        let __t93: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1027f0,
                                &[
                                    rt::sx(__t88),
                                    rt::sx(__t89),
                                    rt::sx(__t90),
                                    rt::sx(__t91),
                                    rt::sx(__t92),
                                    rt::sx(__t93),
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t94: u32 = p;
                        let __t95: u32 = 0u32;
                        {
                            let _ = m.call(0x102728, &[rt::sx(__t94), rt::sx(__t95)], &[]);
                        }
                    };
                    {
                        let __t96: u32 = p;
                        let __t97: u32 = 0x17000000u32;
                        {
                            let _ = m.call(0x102c68, &[rt::sx(__t96), rt::sx(__t97)], &[]);
                        }
                    };
                    x = x.wrapping_add(20i32);
                }
                y = y.wrapping_add(1i32);
            }
            {
                let __t98: u32 = p;
                let __t99: u32 = 0x20000000u32;
                {
                    let _ = m.call(0x102c68, &[rt::sx(__t98), rt::sx(__t99)], &[]);
                }
            };
            {
                let __t100: u32 = p;
                let __t101: u32 = 0u32;
                {
                    let _ = m.call(0x102c80, &[rt::sx(__t100), rt::sx(__t101)], &[]);
                }
            };
            {
                let __t102: u32 = p;
                let __t103: u32 = 0u32;
                {
                    let _ = m.call(0x1028f8, &[rt::sx(__t102), rt::sx(__t103)], &[]);
                }
            };
            {
                let __t104: u32 = p;
                let __t105: u32 = 0x13000000u32;
                {
                    let _ = m.call(0x102c68, &[rt::sx(__t104), rt::sx(__t105)], &[]);
                }
            };
            {
                let __t106: u32 = p;
                let __t107: u32 = 0u32;
                {
                    let _ = m.call(0x102c68, &[rt::sx(__t106), rt::sx(__t107)], &[]);
                }
            };
            {
                let __t108: u32 = p;
                let __t109: u32 = {
                    let __a = (0x4d3610u32
                        .wrapping_add((m.r_u8(0x4ea14au32) as u32).wrapping_mul(0x150)))
                    .wrapping_add(0x10 /* SCR_MATRIX::m10 */);
                    m.r_u32(__a)
                };
                {
                    let _ = m.call(0x102c68, &[rt::sx(__t108), rt::sx(__t109)], &[]);
                }
            };
            {
                let __t110: u32 = p;
                let __t111: u32 = {
                    let __a = (0x4d3610u32
                        .wrapping_add((m.r_u8(0x4ea14au32) as u32).wrapping_mul(0x150)))
                    .wrapping_add(0x14 /* SCR_MATRIX::m14 */);
                    m.r_u32(__a)
                };
                {
                    let _ = m.call(0x102c68, &[rt::sx(__t110), rt::sx(__t111)], &[]);
                }
            };
            {
                let __t112: u32 = p;
                let __t113: u32 = 0x1000404u32;
                {
                    let _ = m.call(0x102c68, &[rt::sx(__t112), rt::sx(__t113)], &[]);
                }
            };
            {
                let __t114: u32 = p;
                let __t115: i32 = 2i32;
                let __t116: i32 = 0i32;
                {
                    let _ = m.call(
                        0x102be8,
                        &[rt::sx(__t114), __t115 as i64 as u64, __t116 as i64 as u64],
                        &[],
                    );
                }
            };
            pPacket = {
                let __t117: u32 = p;
                (m.call(0x1026d0, &[rt::sx(__t117)], &[]).0 as u32)
            };
            path = path.wrapping_add(1i32);
        }
        wb_id = wb_id.wrapping_add(1u32);
    }
    use_size = (pPacket.wrapping_sub(pTag) as i32 / 1);
    {
        let __t118: u32 = pHeap;
        let __t119: u32 = pTag.wrapping_sub(0x10);
        let __t120: i32 = memory_size.wrapping_sub(use_size);
        {
            let _ = m.call(
                0x12c570,
                &[rt::sx(__t118), rt::sx(__t119), __t120 as i64 as u64],
                &[],
            );
        }
    };
    {
        let __t121: u32 = 0x4a0db0u32;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t121)], &[]);
        }
    };
    {
        let __t122: u32 = 0x4a0e20u32;
        let __t123: i32 = use_size;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t122), __t123 as i64 as u64], &[]);
        }
    };
    {
        let __t124: u32 = 0x4a0db0u32;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t124)], &[]);
        }
    };
    {
        let __r = 1u32;
        m.leave(fp);
        return __r;
    }
}

fn make_draw_tag_306ae0__water_malloc(m: &mut Mem<'_>, mut size: u32) -> u32 {
    let mut p: u32 = 0u32;
    let mut pHeap: u32 = 0u32;
    pHeap = 0x4bd6c0u32;
    p = {
        let __t1: u32 = pHeap;
        let __t2: u32 = size.wrapping_add(16u32);
        let __t3: i32 = 16i32;
        (m.call(
            0x12c6c0,
            &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    if !(p != 0) {
        return 0x0u32;
    }
    m.w_i8(p.wrapping_add(off!(WATER_MCB, id)), 87i8);
    m.w_i8((p.wrapping_add(off!(WATER_MCB, id))).wrapping_add(1), 77i8);
    m.w_i8((p.wrapping_add(off!(WATER_MCB, id))).wrapping_add(2), 67i8);
    m.w_i8((p.wrapping_add(off!(WATER_MCB, id))).wrapping_add(3), 66i8);
    {
        let __a = p.wrapping_add(4 /* WATER_MCB::next */);
        let __v = m.r_u32(0x5558a0u32);
        m.w_u32(__a, __v);
    }
    m.w_u32(p.wrapping_add(off!(WATER_MCB, pHeap)), pHeap);
    m.w_u32(0x5558a0u32, p);
    {
        let __t4: u32 = 0x4a0d90u32;
        let __t5: u32 = p;
        let __t6: u32 = size;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[]);
        }
    };
    return p.wrapping_add(0x10);
}

fn make_draw_tag_306ae0__water_free(m: &mut Mem<'_>, mut p: u32) {
    let mut pMcb: u32 = 0u32;
    if (p != 0) {
        pMcb = p.wrapping_sub(0x10);
        m.w_u8(pMcb, 45u8);
        {
            let __t1: u32 = 0x4a0d70u32;
            let __t2: u32 = pMcb;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t1), rt::sx(__t2)], &[]);
            }
        };
    }
}

pub(super) fn run_306ae0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            make_draw_tag_306ae0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, path_num) == 0x3);
    assert!(core::mem::offset_of!(sor_types::WATER_MCB, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::WATER_MCB, pHeap) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mDefine_tbl) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mHeight) == 0x238);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mSize_x) == 0x23c);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mWidth) == 0x234);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpColor) == 0x268);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpDiff_x_buf) == 0x254);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpDiff_z_buf) == 0x25c);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpHeight_buf) == 0x24c);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpTag_buffer) == 0x284);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mpVertex) == 0x264);
};

/// `classWATER::move` at `0x307b80` (176 bytes), from `c_water/307b80_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_307b80(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_307b80_body(&mut m, this)
}

fn move_307b80_body(m: &mut Mem<'_>, this: u32) {
    let mut pNext: u32 = 0u32;
    let mut pMcb: u32 = 0u32;
    pMcb = m.r_u32(this.wrapping_add(off!(classWATER, mpMemory_release)));
    'l0: loop {
        m.step();
        if !((pMcb as u32) != 0u32) {
            break;
        }
        pNext = m.r_u32(pMcb.wrapping_add(off!(WATER_MCB, pNext)));
        {
            let __t1: u32 = m.r_u32(pMcb.wrapping_add(off!(WATER_MCB, pHeap)));
            let __t2: u32 = pMcb;
            {
                let _ = m.call(0x12c5c0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
            }
        };
        {
            let __t3: u32 = 0x4a0e60u32;
            let __t4: u32 = pMcb;
            {
                let _ = m.call(0x126f60, &[rt::sx(__t3), rt::sx(__t4)], &[]);
            }
        };
        pMcb = pNext;
    }
    m.w_u32(
        this.wrapping_add(off!(classWATER, mpMemory_release)),
        0x0u32,
    );
    {
        let __a = this.wrapping_add(off!(classWATER, mpMemory));
        let __v = {
            let __t5: u32 = this;
            let __t6: u32 = m.r_u32(this.wrapping_add(off!(classWATER, mpMemory)));
            (m.call(0x307db0, &[rt::sx(__t5), rt::sx(__t6)], &[]).0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __a = this.wrapping_add(off!(classWATER, mpWater_surface));
        let __v = {
            let __t7: u32 = this;
            let __t8: u32 = m.r_u32(this.wrapping_add(off!(classWATER, mpWater_surface)));
            (m.call(0x307db0, &[rt::sx(__t7), rt::sx(__t8)], &[]).0 as u32)
        };
        m.w_u32(__a, __v);
    }
    pMcb = m.r_u32(this.wrapping_add(off!(classWATER, mpWater_surface)));
    'l0: loop {
        m.step();
        if !((pMcb as u32) != 0u32) {
            break;
        }
        {
            let __t9: u32 = pMcb.wrapping_add(0x10);
            {
                let _ = m.call(0x305530, &[rt::sx(__t9)], &[]);
            }
        };
        pMcb = m.r_u32(pMcb.wrapping_add(off!(WATER_MCB, pNext)));
    }
}

pub(super) fn run_307b80(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_307b80_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::WATER_MCB, pHeap) == 0x8);
    assert!(core::mem::offset_of!(sor_types::WATER_MCB, pNext) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classWATER, mpMemory) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classWATER, mpMemory_release) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classWATER, mpWater_surface) == 0x8);
};

/// `classWATER::delete_water` at `0x307c80` (72 bytes), from `c_water/307c80_delete_water.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn delete_water_307c80(g: &mut dyn Guest, this: u32, pWater: u32) {
    let mut m = Mem::new(g);
    delete_water_307c80_body(&mut m, this, pWater)
}

fn delete_water_307c80_body(m: &mut Mem<'_>, this: u32, mut pWater: u32) {
    let mut self_: u32 = 0u32;
    self_ = this;
    if ((pWater as u32) != (0x0u32 as u32)) {
        m.w_u8(pWater.wrapping_sub(0x10), 45u8);
        let _ = {
            let __t1: u32 = pWater;
            (m.call(0x306810, &[rt::sx(__t1)], &[]).0 as i32)
        };
        let _ = {
            let __t2: i32 = (0x4a0e90u32 as i32);
            let __t3: i32 = (pWater as i32);
            (m.call(0x126f60, &[__t2 as i64 as u64, __t3 as i64 as u64], &[])
                .0 as i32)
        };
    }
    return;
}

pub(super) fn run_307c80(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        delete_water_307c80_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classWATER::create_water` at `0x307cd0` (184 bytes), from `c_water/307cd0_create_water.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn create_water_307cd0(g: &mut dyn Guest, this: u32) -> u32 {
    let mut m = Mem::new(g);
    create_water_307cd0_body(&mut m, this)
}

fn create_water_307cd0_body(m: &mut Mem<'_>, this: u32) -> u32 {
    let mut p: u32 = 0u32;
    let mut pWater: u32 = 0u32;
    let mut pHeap: u32 = 0u32;
    pHeap = 0x4bd6c0u32;
    p = {
        let __t1: u32 = pHeap;
        let __t2: u32 = 0x2c0u32;
        let __t3: i32 = 16i32;
        (m.call(
            0x12c6c0,
            &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    if !(p != 0) {
        return 0x0u32;
    }
    m.w_i8(p.wrapping_add(off!(WATER_MCB, id)), 87i8);
    m.w_i8((p.wrapping_add(off!(WATER_MCB, id))).wrapping_add(1), 77i8);
    m.w_i8((p.wrapping_add(off!(WATER_MCB, id))).wrapping_add(2), 67i8);
    m.w_i8((p.wrapping_add(off!(WATER_MCB, id))).wrapping_add(3), 66i8);
    pWater = p.wrapping_add(0x10);
    {
        let __a = p.wrapping_add(4 /* WATER_MCB::next */);
        let __v = m.r_u32(this.wrapping_add(8 /* classWATER::pTop */));
        m.w_u32(__a, __v);
    }
    m.w_u32(p.wrapping_add(off!(WATER_MCB, pHeap)), pHeap);
    m.w_u32(this.wrapping_add(8 /* classWATER::pTop */), p);
    {
        let __t4: u32 = pWater;
        let __t5: i32 = 0i32;
        let __t6: u32 = 0x2b0u32;
        {
            let _ = m.call(
                0x125d58,
                &[rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6)],
                &[],
            );
        }
    };
    let _ = {
        let __t7: u32 = pWater;
        (m.call(0x306980, &[rt::sx(__t7)], &[]).0 as u32)
    };
    {
        let __t8: u32 = 0x4a0ec0u32;
        let __t9: u32 = pWater;
        {
            let _ = m.call(0x126f60, &[rt::sx(__t8), rt::sx(__t9)], &[]);
        }
    };
    return pWater;
}

pub(super) fn run_307cd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            create_water_307cd0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::WATER_MCB, id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::WATER_MCB, pHeap) == 0x8);
};
