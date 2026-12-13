//! Draft translations of `c_water_ctrl` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classWATER_CTRL::set_data` at `0x361850` (656 bytes), from `c_water_ctrl/361850_set_data.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_data_361850(g: &mut dyn Guest, this: u32, pHdr: u32) -> u8 {
    let mut m = Mem::new(g);
    set_data_361850_body(&mut m, this, pHdr)
}

fn set_data_361850_body(m: &mut Mem<'_>, this: u32, mut pHdr: u32) -> u8 {
    let mut k: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut pinfo: u32 = 0u32;
    let mut pDst: u32 = 0u32;
    let mut m_: u32 = 0u32;
    if (m.r_u32(pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, version))) != 1u32) {
        let _ = {
            let __t1: u32 = 0x4a2030u32;
            (m.call(0x126f60, &[rt::sx(__t1)], &[]).0 as i32)
        };
        return 0u8;
    }
    if (m.r_u32(pHdr /* WATER_CTRL_DATA_HDR::id */) != 0x525457u32) {
        let _ = {
            let __t2: u32 = 0x4a2060u32;
            (m.call(0x126f60, &[rt::sx(__t2)], &[]).0 as i32)
        };
        return 0u8;
    }
    {
        k = 0u32;
        'l0: loop {
            m.step();
            if !(k < 16u32) {
                break;
            }
            if ((m.r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(k.wrapping_mul(4)))
                as u32)
                != 0u32)
            {
                {
                    let __t3: u32 = this;
                    let __t4: u32 = m
                        .r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(k.wrapping_mul(4)));
                    set_data_361850__water_ctrl_release(m, __t3, __t4)
                };
            }
            k = k.wrapping_add(1u32);
        }
    }
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < m.r_u32(pHdr.wrapping_add(8 /* WATER_CTRL_DATA_HDR::num */))) {
            break;
        }
        pinfo = {
            let __t5: u32 = this;
            (m.call(0x361ae0, &[rt::sx(__t5)], &[]).0 as u32)
        };
        {
            let (__d, __s) = (
                pinfo.wrapping_add(0x184 /* WATER_CTRL_WORK::path */),
                ((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x184 /* WATER_CTRL_DATA::path */),
            );
            m.copy(__d, __s, 0x100);
        }
        {
            let (__d, __s) = (
                pinfo.wrapping_add(4 /* WATER_CTRL_WORK::shape */),
                ((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(4 /* WATER_CTRL_DATA::shape */),
            );
            m.copy(__d, __s, 0x180);
        }
        pDst = (m.r_u32(pinfo /* WATER_CTRL_WORK::pwsf */))
            .wrapping_add(off!(classWATER_SURFACE, mDefine_tbl));
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, disp_lv));
            let __v = m.r_u8(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, disp_lv)),
            );
            m.w_u8(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, pri));
            let __v = m.r_u8(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, pri)),
            );
            m.w_u8(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, active));
            let __v = m.r_u8(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, active)),
            );
            m.w_u8(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, path_num));
            let __v = m.r_i8(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, path_num)),
            );
            m.w_i8(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, min_pos_x));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, min_pos_x)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, min_pos_z));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, min_pos_z)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, max_pos_x));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, max_pos_x)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, max_pos_z));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, max_pos_z)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, height));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, height)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, influence));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, influence)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, min_height));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, min_height)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, max_height));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, max_height)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, decline_rate));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, decline_rate)),
            );
            m.w_u32(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, x_div_num));
            let __v = m.r_u16(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, x_div_num)),
            );
            m.w_u16(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, z_div_num));
            let __v = m.r_u16(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, z_div_num)),
            );
            m.w_u16(__a, __v);
        }
        {
            let __a = pDst.wrapping_add(off!(WATER_DEFINE, reserved));
            let __v = m.r_u32(
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, reserved)),
            );
            m.w_u32(__a, __v);
        }
        {
            let (__d, __s) = (
                pDst.wrapping_add(off!(WATER_DEFINE, param)),
                (((pHdr.wrapping_add(off!(WATER_CTRL_DATA_HDR, data)))
                    .wrapping_add(i.wrapping_mul(0x4c0)))
                .wrapping_add(0x290 /* WATER_CTRL_DATA::define */))
                .wrapping_add(off!(WATER_DEFINE, param)),
            );
            m.copy(__d, __s, 0x200);
        }
        i = i.wrapping_add(1u32);
    }
    {
        m_ = 0u32;
        'l0: loop {
            m.step();
            if !(m_ < 16u32) {
                break;
            }
            if ((m.r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(m_.wrapping_mul(4)))
                as u32)
                != 0u32)
            {
                {
                    let __t6: u32 = {
                        let __a = m.r_u32((this /* classWATER_CTRL::mpWork */).wrapping_add(m_.wrapping_mul(4))) /* WATER_CTRL_WORK::pwsf */;
                        m.r_u32(__a)
                    };
                    {
                        let _ = m.call(0x306570, &[rt::sx(__t6)], &[]);
                    }
                };
                {
                    let __t7: u32 = this;
                    let __t8: u32 = m.r_u32(
                        (this/* classWATER_CTRL::mpWork */).wrapping_add(m_.wrapping_mul(4)),
                    );
                    {
                        let _ = m.call(0x361340, &[rt::sx(__t7), rt::sx(__t8)], &[]);
                    }
                };
            }
            m_ = m_.wrapping_add(1u32);
        }
    }
    return 1u8;
}

fn set_data_361850__water_ctrl_release(m: &mut Mem<'_>, this: u32, mut pWork: u32) {
    let mut j: u32 = 0u32;
    if ((pWork as u32) != 0u32) {
        {
            let __t1: u32 = 0x5558a0u32;
            let __t2: u32 = m.r_u32(pWork /* WATER_CTRL_WORK::pwsf */);
            {
                let _ = m.call(0x307c80, &[rt::sx(__t1), rt::sx(__t2)], &[]);
            }
        };
        j = 0u32;
        'l0: loop {
            m.step();
            if !(j < 16u32) {
                break;
            }
            if ((m.r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(j.wrapping_mul(4)))
                as u32)
                == (pWork as u32))
            {
                m.w_u32(
                    (this/* classWATER_CTRL::mpWork */).wrapping_add(j.wrapping_mul(4)),
                    0x0u32,
                );
            }
            j = j.wrapping_add(1u32);
        }
        {
            let __t3: u32 = 0x4bd6c0u32;
            let __t4: u32 = pWork;
            {
                let _ = m.call(0x12c5c0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
            }
        };
    }
}

pub(super) fn run_361850(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        set_data_361850_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as u64,
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::WATER_CTRL_DATA_HDR, data) == 0x10);
    assert!(core::mem::offset_of!(sor_types::WATER_CTRL_DATA_HDR, version) == 0x4);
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
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, reserved) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, x_div_num) == 0x28);
    assert!(core::mem::offset_of!(sor_types::WATER_DEFINE, z_div_num) == 0x2a);
    assert!(core::mem::offset_of!(sor_types::classWATER_SURFACE, mDefine_tbl) == 0x0);
};

/// `classWATER_CTRL::create` at `0x361ae0` (244 bytes), from `c_water_ctrl/361ae0_create.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn create_361ae0(g: &mut dyn Guest, this: u32) -> u32 {
    let mut m = Mem::new(g);
    create_361ae0_body(&mut m, this)
}

fn create_361ae0_body(m: &mut Mem<'_>, this: u32) -> u32 {
    let mut i: u32 = 0u32;
    let mut pSurf: u32 = 0u32;
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 16u32) {
            break;
        }
        if ((m.r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4))) as u32)
            == 0u32)
        {
            {
                let __a = (this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4));
                let __v = {
                    let __t1: u32 = 0x4bd6c0u32;
                    let __t2: u32 = 0x284u32;
                    let __t3: i32 = 16i32;
                    (m.call(
                        0x12c6c0,
                        &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                        &[],
                    )
                    .0 as u32)
                };
                m.w_u32(__a, __v);
            }
            {
                let __t4: u32 =
                    m.r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4)));
                let __t5: i32 = 0i32;
                let __t6: u32 = 0x284u32;
                {
                    let _ = m.call(
                        0x125d58,
                        &[rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6)],
                        &[],
                    );
                }
            };
            {
                let __a = m.r_u32((this /* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4))) /* WATER_CTRL_WORK::mpWater */;
                let __v = {
                    let __t7: u32 = 0x5558a0u32;
                    (m.call(0x307cd0, &[rt::sx(__t7)], &[]).0 as u32)
                };
                m.w_u32(__a, __v);
            }
            pSurf = {
                let __a = m.r_u32((this /* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4))) /* WATER_CTRL_WORK::mpWater */;
                m.r_u32(__a)
            };
            {
                let __a = (m
                    .r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4))))
                .wrapping_add(4 /* WATER_CTRL_WORK::mType */);
                let __v = 2u8;
                m.w_u8(__a, __v);
            }
            {
                let __a = (m
                    .r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4))))
                .wrapping_add(0x14 /* WATER_CTRL_WORK::mHalf_w */);
                let __v = (Ps2F32::from_bits(0x3f000000) /* 0.5 */ * (m.r_f32(pSurf.wrapping_add(0xc /* WATER_SURFACE::mMax_x */)) - m.r_f32(pSurf.wrapping_add(4 /* WATER_SURFACE::mMin_x */))));
                m.w_f32(__a, __v);
            }
            {
                let __a = (m
                    .r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4))))
                .wrapping_add(0x18 /* WATER_CTRL_WORK::mHalf_d */);
                let __v = (Ps2F32::from_bits(0x3f000000) /* 0.5 */ * (m.r_f32(pSurf.wrapping_add(0x10 /* WATER_SURFACE::mMax_z */)) - m.r_f32(pSurf.wrapping_add(8 /* WATER_SURFACE::mMin_z */))));
                m.w_f32(__a, __v);
            }
            {
                let __t8: u32 = this;
                let __t9: u32 =
                    m.r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4)));
                {
                    let _ = m.call(0x361340, &[rt::sx(__t8), rt::sx(__t9)], &[]);
                }
            };
            return m.r_u32((this/* classWATER_CTRL::mpWork */).wrapping_add(i.wrapping_mul(4)));
        }
        i = i.wrapping_add(1u32);
    }
    return 0x0u32;
}

pub(super) fn run_361ae0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            create_361ae0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32,
        ),
        Ps2F32::ZERO,
    )
}

/// `classWATER_CTRL::move` at `0x3620c0` (76 bytes), from `c_water_ctrl/3620c0_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_3620c0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_3620c0_body(&mut m, this)
}

fn move_3620c0_body(m: &mut Mem<'_>, this: u32) {
    let mut self_: u32 = 0u32;
    self_ = this;
    if ((m.r_u32(0x4ea170u32) & 0x10000000u32) == 0u32) {
        {
            let __t1: u32 = self_;
            {
                let _ = m.call(0x361be0, &[rt::sx(__t1)], &[]);
            }
        };
    }
    {
        let __t2: u32 = 0x5558a0u32;
        {
            let _ = m.call(0x307b80, &[rt::sx(__t2)], &[]);
        }
    };
    {
        let __t3: u32 = 0x5558a0u32;
        {
            let _ = m.call(0x307b30, &[rt::sx(__t3)], &[]);
        }
    };
    return;
}

pub(super) fn run_3620c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_3620c0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}
