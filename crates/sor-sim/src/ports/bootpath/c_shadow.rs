//! `c_shadow` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classSHADOW::shadowmap_draw` at `0x3c1be0` (6856 bytes), from `c_shadow/3c1be0_shadowmap_draw.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - C++ references: passed as pointers
pub fn shadowmap_draw_3c1be0(g: &mut dyn Guest, this: u32, pHeader: u32) {
    let mut m = Mem::new(g);
    shadowmap_draw_3c1be0_body(&mut m, this, pHeader)
}

fn shadowmap_draw_3c1be0_body(m: &mut Mem<'_>, this: u32, mut pHeader: u32) {
    let fp = m.enter(0x40);
    let mut clear: u32 = 0u32;
    let mut size: u32 = 0u32;
    let mut vu: u32 = 0u32;
    let mut pMat: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    let mut id: u32 = 0u32;
    let mut mode: u32 = 0u32;
    let mut pTop: u32 = 0u32;
    let mut pTop2: u32 = 0u32;
    let mut radius: Ps2F32 = Ps2F32::ZERO;
    let mut alpha: u8 = 0u8;
    let mut tbp: u32 = 0u32;
    let mut k: u32 = 0u32;
    let mut pTbl: u32 = 0u32;
    let mut lid: i32 = 0i32;
    let mut x: u32 = 0u32;
    let mut k_2: u32 = 0u32;
    let mut pTbl_2: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut pScr: u32 = 0u32;
    let mut pTbl_3: u32 = 0u32;
    let mut k_3: u32 = 0u32;
    let mut clut128: u32 = 0u32;
    let mut cc: u32 = 0u32;
    let mut n: u32 = 0u32;
    let mut x_2: u32 = 0u32;
    let mut x_3: u32 = 0u32;
    let mut clut128_2: u32 = 0u32;
    let mut cc_2: u32 = 0u32;
    let mut n_2: u32 = 0u32;
    let mut x_4: u32 = 0u32;
    let mut pEnd: u32 = 0u32;
    let mut pEnd_2: u32 = 0u32;
    pMod = m.r_u32(pHeader.wrapping_add(4 /* SHADOW_MODEL_WORK::pMod */));
    if (({ let __a = (m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(8 /* MOD_PARTS_HEAD::pRoot */); m.r_u32(__a) } as u32) != 0u32) {
        {
            let __t1: u32 = (fp + 0x10);
            let __t2: u32 = ((m.r_u32(pMod.wrapping_add(0x90 /* classMODEL::mpWmat */))).wrapping_add(({ let __a = ({ let __a = (m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(8 /* MOD_PARTS_HEAD::pRoot */); m.r_u32(__a) }).wrapping_add(0x18 /* MOD_PARTS_ROOT::jnt */); m.r_i32(__a) } as u32).wrapping_mul(0x40))).wrapping_add(0x30);
            shadowmap_draw_3c1be0__scevu0copyvector(m, __t1, __t2)
        };
        radius = { let __a = ({ let __a = (m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(8 /* MOD_PARTS_HEAD::pRoot */); m.r_u32(__a) }).wrapping_add(0x1c /* MOD_PARTS_ROOT::radius */); m.r_f32(__a) };
    } else {
        {
            let __a = (fp + 0x10);
            let __v = { let __a = m.r_u32(pMod.wrapping_add(0x88 /* classMODEL::pPos */)); m.r_u32(__a) };
            m.w_u32(__a, __v);
        }
        {
            let __a = (fp + 0x10).wrapping_add(4);
            let __v = { let __a = (m.r_u32(pMod.wrapping_add(0x88 /* classMODEL::pPos */))).wrapping_add(4); m.r_u32(__a) };
            m.w_u32(__a, __v);
        }
        {
            let __a = (fp + 0x10).wrapping_add(8);
            let __v = { let __a = (m.r_u32(pMod.wrapping_add(0x88 /* classMODEL::pPos */))).wrapping_add(8); m.r_u32(__a) };
            m.w_u32(__a, __v);
        }
        m.w_f32((fp + 0x10).wrapping_add(0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
        radius = Ps2F32::from_bits(0x43960000) /* 300.0 */;
    }
    for __i in 0..16u32 {
        m.w_u8((fp + 0x30) + __i, 0);
    }
    m.w_f32(((fp + 0x30) + 0), Ps2F32::from_bits(0x00000000) /* 0.0 */);
    m.w_f32(((fp + 0x30) + 4), Ps2F32::from_bits(0xbf800000) /* -1.0 */);
    m.w_f32(((fp + 0x30) + 8), Ps2F32::from_bits(0x00000000) /* 0.0 */);
    m.w_f32(((fp + 0x30) + 0xc), Ps2F32::from_bits(0x00000000) /* 0.0 */);
    id = 1u32;
    clear = 1u32;
    alpha = 128u8;
    mode = 1u32;
    's0: {
        match m.r_i32(pHeader /* SHADOW_MODEL_WORK::type */) {
            3i32 => {
                id = (m.r_u8(pHeader.wrapping_add(0x10 /* SHADOW_MODEL_WORK::id */)) as u32);
                clear = (m.r_u8(pHeader.wrapping_add(0x11 /* SHADOW_MODEL_WORK::clear */)) as u32);
                mode = (m.r_u8(pHeader.wrapping_add(0x13 /* SHADOW_MODEL_WORK::mode */)) as u32);
                alpha = m.r_u8(pHeader.wrapping_add(0x12 /* SHADOW_MODEL_WORK::alpha */));
                {
                    let __t3: u32 = (fp + 0x30);
                    let __t4: u32 = pHeader.wrapping_add(0x20 /* SHADOW_MODEL_WORK::dir */);
                    {
                    let _ = m.call(0x103b48, &[rt::sx(__t3), rt::sx(__t4)], &[]);
                }
                };
                {
                    let __t5: u32 = (fp + 0x20);
                    let __t6: u32 = pHeader.wrapping_add(0x20 /* SHADOW_MODEL_WORK::dir */);
                    {
                    let _ = m.call(0x103b48, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                }
                };
            }
            4i32 => {
                id = (m.r_u8(pHeader.wrapping_add(0x10 /* SHADOW_MODEL_WORK::id */)) as u32);
                clear = (m.r_u8(pHeader.wrapping_add(0x11 /* SHADOW_MODEL_WORK::clear */)) as u32);
                mode = (m.r_u8(pHeader.wrapping_add(0x13 /* SHADOW_MODEL_WORK::mode */)) as u32);
                alpha = m.r_u8(pHeader.wrapping_add(0x12 /* SHADOW_MODEL_WORK::alpha */));
                {
                    let __t7: u32 = (fp + 0x30);
                    let __t8: u32 = pHeader.wrapping_add(0x20 /* SHADOW_MODEL_WORK::dir */);
                    {
                    let _ = m.call(0x103b48, &[rt::sx(__t7), rt::sx(__t8)], &[]);
                }
                };
                {
                    let __t9: u32 = (fp + 0x20);
                    let __t10: u32 = pHeader.wrapping_add(0x20 /* SHADOW_MODEL_WORK::dir */);
                    {
                    let _ = m.call(0x103b48, &[rt::sx(__t9), rt::sx(__t10)], &[]);
                }
                };
            }
            _ => {}
        }
    }
    size = (m.r_u16(0x4b1880u32.wrapping_add(id.wrapping_mul(2))) as u32);
    's0: {
        match mode {
            0u32 => {
            }
            1u32 => {
                {
                    let __t11: u32 = (fp + 0x30);
                    let __t12: u32 = (fp + 0x30);
                    {
                    let _ = m.call(0x1030c0, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                }
                };
                m.w_f32((fp + 0x30).wrapping_add(0xc), Ps2F32::from_bits(0x00000000) /* 0.0 */);
                {
                    let __t13: u32 = (fp + 0x30);
                    let __t14: u32 = (fp + 0x30);
                    let __t15: Ps2F32 = Ps2F32::from_bits(0xc5800000) /* -4096.0 */;
                    {
                    let _ = m.call(0x103268, &[rt::sx(__t13), rt::sx(__t14)], &[__t15]);
                }
                };
                {
                    let __t16: u32 = (fp + 0x20);
                    let __t17: u32 = (fp + 0x10);
                    let __t18: u32 = (fp + 0x30);
                    {
                    let _ = m.call(0x103220, &[rt::sx(__t16), rt::sx(__t17), rt::sx(__t18)], &[]);
                }
                };
            }
            _ => {}
        }
    }
    pMat = {
        let __t19: u32 = 0x4ea140u32;
        let __t20: u32 = 0x1c0u32;
        (m.call(0x1e8f00, &[rt::sx(__t19), rt::sx(__t20)], &[]).0 as u32)
    };
    {
        let __t21: u32 = pMat;
        let __t22: u32 = (fp + 0x20);
        let __t23: u32 = (fp + 0x10);
        let __t24: Ps2F32 = radius;
        let __t25: u32 = size;
        let __t26: u8 = (m.r_i32(pHeader /* SHADOW_MODEL_WORK::type */) as u8);
        {
        let _ = m.call(0x3c6af0, &[rt::sx(__t21), rt::sx(__t22), rt::sx(__t23), rt::sx(__t25), __t26 as u64], &[__t24]);
    }
    };
    {
        let __a = (fp + 0);
        let __v = (((m.r_u32(0x4ecd3cu32) as u32).wrapping_add(15u32) & 0xfffffff0u32) as u32);
        m.w_u32(__a, __v);
    }
    pTop = m.r_u32((fp + 0));
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
        let __v = 0x50000000u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
        let __v = (m.r_u32(0x4b1f90u32) as u32);
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __t27 = (fp + 0);
        {
            let __a = __t27;
            let __v = (m.r_u32(__t27)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    if (m.r_i32(pHeader /* SHADOW_MODEL_WORK::type */) == 3i32) {
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
            let __v = 0x50000000u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
            let __v = (m.r_u32(0x566990u32.wrapping_add(id.wrapping_mul(8))) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __t28 = (fp + 0);
            {
                let __a = __t28;
                let __v = (m.r_u32(__t28)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
    } else {
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
            let __v = 0x50000000u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
            let __v = (m.r_u32((0x566990u32.wrapping_add(id.wrapping_mul(8))).wrapping_add(4)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __t29 = (fp + 0);
            {
                let __a = __t29;
                let __v = (m.r_u32(__t29)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
        let __v = 0x30000010u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
        let __v = (pMat as u32);
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
        let __v = 0x1000404u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = 0x6c1003f0u32;
        m.w_u32(__a, __v);
    }
    {
        let __t30 = (fp + 0);
        {
            let __a = __t30;
            let __v = (m.r_u32(__t30)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        tbp = (m.r_u32(0x4d3620u32) & 0x3ffu32);
        {
            let __t31: u32 = (fp + 0);
            let __t32: u32 = 0x10000000u32;
            let __t33: u32 = 0x1000404u32;
            let __t34: u32 = 0x6c0203ecu32;
            shadowmap_draw_3c1be0__dma_open4(m, __t31, __t32, __t33, __t34)
        };
        {
            let __t35: u32 = (fp + 0);
            let __t36: u64 = 0x1000000000000000u64;
            let __t37: u64 = 14u64;
            shadowmap_draw_3c1be0__gif_open(m, __t35, __t36, __t37)
        };
        {
            let __a = ((m.r_u32((fp + 0))).wrapping_sub(0x10) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = tbp;
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0xc20020f00u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 7u64;
        m.w_u64(__a, __v);
    }
    {
        let __t38 = (fp + 0);
        {
            let __a = __t38;
            let __v = (m.r_u32(__t38)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t39: u32 = m.r_u32((fp + 0));
        let __t40: i32 = 1i32;
        shadowmap_draw_3c1be0__gif_close(m, __t39, __t40)
    };
    {
        let __t41: u32 = m.r_u32((fp + 0));
        shadowmap_draw_3c1be0__dma_close(m, __t41)
    };
    {
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = (((m.r_u32(pMod.wrapping_add(0x164 /* classMODEL::addr */)) as u64) & 0xfffffffu64).wrapping_shl(32u32) | (((({ let __a = (m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(2 /* MOD_PARTS_HEAD::vnum */); m.r_u16(__a) } as i32).wrapping_shl(2u32) as i64) | 0x30000000i64) as u64));
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = ((({ let __a = (m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(2 /* MOD_PARTS_HEAD::vnum */); m.r_u16(__a) } as i32).wrapping_shl(18u32) | 0x6c000000i32) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __t42 = (fp + 0);
            {
                let __a = __t42;
                let __v = (m.r_u32(__t42)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        vu = 16u32;
        k = 0u32;
        'l0: loop {
            m.step();
            if !((k < (m.r_u16(pMod.wrapping_add(0x68 /* classMODEL::parts_num */)) as u32))) {
                break;
            }
            'c0: {
                pTbl = ((m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(0x10 /* MOD_PARTS_HEAD::tbl */)).wrapping_add(k.wrapping_mul(0x50));
                if !(({ let __a = ((m.r_u32(pMod.wrapping_add(0x7c /* classMODEL::pPartsWork */))).wrapping_add(k.wrapping_mul(0x180))).wrapping_add(4 /* MOD_PARTS_WORK::flag */); m.r_u32(__a) } & 0x3000000u32) != 0) {
                    break 'c0;
                }
                if (m.r_i32(pHeader /* SHADOW_MODEL_WORK::type */) == 4i32) {
                    if !(((m.r_u8(pTbl.wrapping_add(0x18 /* MOD_PARTS_TBL::flag */)) as i32) & 1i32) != 0) {
                        break 'c0;
                    }
                } else {
                    if !(((m.r_u8(pTbl.wrapping_add(0x18 /* MOD_PARTS_TBL::flag */)) as i32) & 2i32) != 0) {
                        break 'c0;
                    }
                }
                {
                    let __a = (fp + 0);
                    let __v = {
                    let __t43: u32 = 0x564980u32;
                    let __t44: u32 = m.r_u32((fp + 0));
                    let __t45: u32 = pMod;
                    let __t46: u32 = k;
                    let __t47: u32 = vu;
                    let __t48: i32 = (-1i32);
                    (m.call(0x3befa0, &[rt::sx(__t43), rt::sx(__t44), rt::sx(__t45), rt::sx(__t46), rt::sx(__t47), __t48 as i64 as u64], &[]).0 as u32)
                };
                    m.w_u32(__a, __v);
                }
                vu = 20u32;
            }
            k = k.wrapping_add(1u32);
        }
        {
            let __t49: u32 = (fp + 0);
            let __t50: u32 = 0x10000000u32;
            let __t51: u32 = 0x11000000u32;
            let __t52: u32 = 0u32;
            shadowmap_draw_3c1be0__dma_open4(m, __t49, __t50, __t51, __t52)
        };
    }
    if (clear != 0) {
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
            let __v = 0x50000000u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
            let __v = (m.r_u32(0x4b1fa0u32.wrapping_add(id.wrapping_mul(4))) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __t53 = (fp + 0);
            {
                let __a = __t53;
                let __v = (m.r_u32(__t53)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
    }
    {
        lid = (m.r_u8(0x4ea14au32) as i32);
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
            let __v = 0x30000004u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
            let __v = ((0x4d3610u32.wrapping_add((lid as u32).wrapping_mul(0x150))).wrapping_add(0x20 /* LIGHT_SET::m1 */) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
            let __v = 0x1000404u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = 0x6c0403f0u32;
            m.w_u32(__a, __v);
        }
        {
            let __t54 = (fp + 0);
            {
                let __a = __t54;
                let __v = (m.r_u32(__t54)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
            let __v = 0x30000004u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
            let __v = ((0x4d3610u32.wrapping_add((lid as u32).wrapping_mul(0x150))).wrapping_add(0x60 /* LIGHT_SET::m2 */) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
            let __v = 0x1000404u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = 0x6c0403f4u32;
            m.w_u32(__a, __v);
        }
        {
            let __t55 = (fp + 0);
            {
                let __a = __t55;
                let __v = (m.r_u32(__t55)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
        let __v = 0x30000004u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
        let __v = ((pMat /* SHADOWMAP_VU_MATRIX::m */).wrapping_add(0x100) as u32);
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
        let __v = 0x1000404u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = 0x6c0403fcu32;
        m.w_u32(__a, __v);
    }
    {
        let __t56 = (fp + 0);
        {
            let __a = __t56;
            let __v = (m.r_u32(__t56)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t57: u32 = (fp + 0);
        let __t58: u32 = 0x10000000u32;
        let __t59: u32 = 0x11000000u32;
        let __t60: u32 = 0u32;
        shadowmap_draw_3c1be0__dma_open4(m, __t57, __t58, __t59, __t60)
    };
    {
        let __t61: u32 = (fp + 0);
        shadowmap_draw_3c1be0__vif_open(m, __t61)
    };
    {
        let __t62: u32 = (fp + 0);
        let __t63: u64 = 0x1000000000000000u64;
        let __t64: u64 = 14u64;
        shadowmap_draw_3c1be0__gif_open(m, __t62, __t63, __t64)
    };
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0xff00000000080078u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 77u64;
        m.w_u64(__a, __v);
    }
    {
        let __t65 = (fp + 0);
        {
            let __a = __t65;
            let __v = (m.r_u32(__t65)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x310000b0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 79u64;
        m.w_u64(__a, __v);
    }
    {
        let __t66 = (fp + 0);
        {
            let __a = __t66;
            let __v = (m.r_u32(__t66)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0xdf000001ff0000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 65u64;
        m.w_u64(__a, __v);
    }
    {
        let __t67 = (fp + 0);
        {
            let __a = __t67;
            let __v = (m.r_u32(__t67)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = { let __a = (m.r_u32(0x4ec270u32.wrapping_add(0xc /* GS::p */))).wrapping_add(0x40); m.r_u64(__a) };
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 25u64;
        m.w_u64(__a, __v);
    }
    {
        let __t68 = (fp + 0);
        {
            let __a = __t68;
            let __v = (m.r_u32(__t68)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x31001u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 72u64;
        m.w_u64(__a, __v);
    }
    {
        let __t69 = (fp + 0);
        {
            let __a = __t69;
            let __v = (m.r_u32(__t69)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 6u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __t70 = (fp + 0);
        {
            let __a = __t70;
            let __v = (m.r_u32(__t70)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x200u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 27u64;
        m.w_u64(__a, __v);
    }
    {
        let __t71 = (fp + 0);
        {
            let __a = __t71;
            let __v = (m.r_u32(__t71)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 1u64;
        m.w_u64(__a, __v);
    }
    {
        let __t72 = (fp + 0);
        {
            let __a = __t72;
            let __v = (m.r_u32(__t72)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        x = 0u32;
        'l0: loop {
            m.step();
            if !((x < 0x200u32)) {
                break;
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = (((x as u64) | (x.wrapping_add(31u32) as u64).wrapping_shl(16u32)) | 0xdf000000000000u64);
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 65u64;
                m.w_u64(__a, __v);
            }
            {
                let __t73 = (fp + 0);
                {
                    let __a = __t73;
                    let __v = (m.r_u32(__t73)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0x79007000u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 13u64;
                m.w_u64(__a, __v);
            }
            {
                let __t74 = (fp + 0);
                {
                    let __a = __t74;
                    let __v = (m.r_u32(__t74)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0x87009000u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 5u64;
                m.w_u64(__a, __v);
            }
            {
                let __t75 = (fp + 0);
                {
                    let __a = __t75;
                    let __v = (m.r_u32(__t75)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            x = x.wrapping_add(32u32);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0xdf000001ff0000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 65u64;
        m.w_u64(__a, __v);
    }
    {
        let __t76 = (fp + 0);
        {
            let __a = __t76;
            let __v = (m.r_u32(__t76)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x218u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 27u64;
        m.w_u64(__a, __v);
    }
    {
        let __t77 = (fp + 0);
        {
            let __a = __t77;
            let __v = (m.r_u32(__t77)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x51001u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 72u64;
        m.w_u64(__a, __v);
    }
    {
        let __t78 = (fp + 0);
        {
            let __a = __t78;
            let __v = (m.r_u32(__t78)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t79: u32 = m.r_u32((fp + 0));
        let __t80: i32 = 1i32;
        shadowmap_draw_3c1be0__gif_close(m, __t79, __t80)
    };
    {
        let __t81: u32 = m.r_u32((fp + 0));
        shadowmap_draw_3c1be0__vif_close(m, __t81)
    };
    {
        let __t82: u32 = m.r_u32((fp + 0));
        shadowmap_draw_3c1be0__dma_close(m, __t82)
    };
    {
        let __t83: u32 = (fp + 0);
        let __t84: u32 = 0x10000000u32;
        let __t85: u32 = 0x1000404u32;
        let __t86: u32 = 0x6c0203ecu32;
        shadowmap_draw_3c1be0__dma_open4(m, __t83, __t84, __t85, __t86)
    };
    {
        let __t87: u32 = (fp + 0);
        let __t88: u64 = 0x1000000000000000u64;
        let __t89: u64 = 14u64;
        shadowmap_draw_3c1be0__gif_open(m, __t87, __t88, __t89)
    };
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = (((((size.wrapping_shr(6u32) as u64).wrapping_shl(14u32) | 0x1b00f80u64) | ({
        let __t90: i32 = (size as i32);
        (m.call(0x3c7190, &[__t90 as i64 as u64], &[]).0 as u32)
    } as u64).wrapping_shl(26u32)) | ({
        let __t91: i32 = (size as i32);
        (m.call(0x3c7190, &[__t91 as i64 as u64], &[]).0 as u32)
    } as u64).wrapping_shl(30u32)) | 0x2003df8400000000u64);
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 7u64;
        m.w_u64(__a, __v);
    }
    {
        let __t92 = (fp + 0);
        {
            let __a = __t92;
            let __v = (m.r_u32(__t92)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t93: u32 = m.r_u32((fp + 0));
        let __t94: i32 = 1i32;
        shadowmap_draw_3c1be0__gif_close(m, __t93, __t94)
    };
    {
        let __t95: u32 = m.r_u32((fp + 0));
        shadowmap_draw_3c1be0__dma_close(m, __t95)
    };
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
        let __v = 0x30000004u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
        let __v = ((pMat /* SHADOWMAP_VU_MATRIX::m */).wrapping_add(0x140) as u32);
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
        let __v = 0x1000404u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = 0x6c0403fcu32;
        m.w_u32(__a, __v);
    }
    {
        let __t96 = (fp + 0);
        {
            let __a = __t96;
            let __v = (m.r_u32(__t96)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    if (m.r_i32(pHeader /* SHADOW_MODEL_WORK::type */) == 4i32) {
        {
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = (((m.r_u32(pMod.wrapping_add(0x164 /* classMODEL::addr */)) as u64) & 0xfffffffu64).wrapping_shl(32u32) | (((({ let __a = (m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(2 /* MOD_PARTS_HEAD::vnum */); m.r_u16(__a) } as i32).wrapping_shl(2u32) as i64) | 0x30000000i64) as u64));
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
                let __v = 0u32;
                m.w_u32(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
                let __v = ((({ let __a = (m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(2 /* MOD_PARTS_HEAD::vnum */); m.r_u16(__a) } as i32).wrapping_shl(18u32) | 0x6c000000i32) as u32);
                m.w_u32(__a, __v);
            }
            {
                let __t97 = (fp + 0);
                {
                    let __a = __t97;
                    let __v = (m.r_u32(__t97)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            vu = 16u32;
            k_2 = 0u32;
            'l0: loop {
                m.step();
                if !((k_2 < (m.r_u16(pMod.wrapping_add(0x68 /* classMODEL::parts_num */)) as u32))) {
                    break;
                }
                'c0: {
                    pTbl_2 = ((m.r_u32(pMod.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(0x10 /* MOD_PARTS_HEAD::tbl */)).wrapping_add(k_2.wrapping_mul(0x50));
                    if !(({ let __a = ((m.r_u32(pMod.wrapping_add(0x7c /* classMODEL::pPartsWork */))).wrapping_add(k_2.wrapping_mul(0x180))).wrapping_add(4 /* MOD_PARTS_WORK::flag */); m.r_u32(__a) } & 0x3000000u32) != 0) {
                        break 'c0;
                    }
                    if (m.r_i32(pHeader /* SHADOW_MODEL_WORK::type */) == 4i32) {
                        if !(((m.r_u8(pTbl_2.wrapping_add(0x18 /* MOD_PARTS_TBL::flag */)) as i32) & 1i32) != 0) {
                            break 'c0;
                        }
                    } else {
                        if !(((m.r_u8(pTbl_2.wrapping_add(0x18 /* MOD_PARTS_TBL::flag */)) as i32) & 2i32) != 0) {
                            break 'c0;
                        }
                    }
                    {
                        let __a = (fp + 0);
                        let __v = {
                        let __t98: u32 = 0x564980u32;
                        let __t99: u32 = m.r_u32((fp + 0));
                        let __t100: u32 = pMod;
                        let __t101: u32 = k_2;
                        let __t102: u32 = vu;
                        let __t103: i32 = (-1i32);
                        (m.call(0x3befa0, &[rt::sx(__t98), rt::sx(__t99), rt::sx(__t100), rt::sx(__t101), rt::sx(__t102), __t103 as i64 as u64], &[]).0 as u32)
                    };
                        m.w_u32(__a, __v);
                    }
                    vu = 20u32;
                }
                k_2 = k_2.wrapping_add(1u32);
            }
            {
                let __t104: u32 = (fp + 0);
                let __t105: u32 = 0x10000000u32;
                let __t106: u32 = 0x11000000u32;
                let __t107: u32 = 0u32;
                shadowmap_draw_3c1be0__dma_open4(m, __t104, __t105, __t106, __t107)
            };
        }
    }
    vu = 22u32;
    {
        i = 0u32;
        'l0: loop {
            m.step();
            if !((i < (m.r_u8(0x4c45b0u32.wrapping_add(9 /* SCR_SYS::num */)) as u32))) {
                break;
            }
            pScr = (0x4c45b0u32.wrapping_add(0x20 /* SCR_SYS::scr */)).wrapping_add(i.wrapping_mul(0x2220));
            pTbl_3 = (m.r_u32(pScr.wrapping_add(0x78 /* classMODEL::pParts */))).wrapping_add(0x10 /* MOD_PARTS_HEAD::tbl */);
            k_3 = 0u32;
            'l1: loop {
                m.step();
                if !((k_3 < (m.r_u16(pScr.wrapping_add(0x68 /* classMODEL::parts_num */)) as u32))) {
                    break;
                }
                if ((m.r_i32((pTbl_3.wrapping_add(k_3.wrapping_mul(0x50))).wrapping_add(0x1c /* MOD_PARTS_TBL::attr */)) & 0x800i32) != 0) {
                    if !(({
                        let __t108: u32 = (pMat /* SHADOWMAP_VU_MATRIX::m */).wrapping_add(0x180);
                        let __t109: u32 = pTbl_3.wrapping_add(k_3.wrapping_mul(0x50)) /* MOD_PARTS_TBL::sphere */;
                        shadowmap_draw_3c1be0__vu0viewclipflag5(m, __t108, __t109)
                    } & 240i32) != 0) {
                        {
                            let __a = (fp + 0);
                            let __v = {
                            let __t110: u32 = 0x564980u32;
                            let __t111: u32 = m.r_u32((fp + 0));
                            let __t112: u32 = pScr;
                            let __t113: u32 = k_3;
                            let __t114: u32 = vu;
                            (m.call(0x3bedd0, &[rt::sx(__t110), rt::sx(__t111), rt::sx(__t112), rt::sx(__t113), rt::sx(__t114)], &[]).0 as u32)
                        };
                            m.w_u32(__a, __v);
                        }
                    }
                }
                k_3 = k_3.wrapping_add(1u32);
            }
            i = i.wrapping_add(1u32);
        }
    }
    {
        let __t115: u32 = (fp + 0);
        let __t116: u32 = 0x10000000u32;
        let __t117: u32 = 0x11000000u32;
        let __t118: u32 = 0u32;
        shadowmap_draw_3c1be0__dma_open4(m, __t115, __t116, __t117, __t118)
    };
    if (m.r_i32(pHeader /* SHADOW_MODEL_WORK::type */) == 4i32) {
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
            let __v = 0x50000000u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
            let __v = (m.r_u32(0x4b1f94u32) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
            let __v = 0u32;
            m.w_u32(__a, __v);
        }
        {
            let __t119 = (fp + 0);
            {
                let __a = __t119;
                let __v = (m.r_u32(__t119)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t120: u32 = (fp + 0);
            let __t121: u32 = 0x10000000u32;
            shadowmap_draw_3c1be0__dma_open(m, __t120, __t121)
        };
        {
            let __t122: u32 = (fp + 0);
            shadowmap_draw_3c1be0__vif_open_in(m, __t122)
        };
        {
            let __t123: u32 = (fp + 0);
            let __t124: u64 = 0x1000000000000000u64;
            let __t125: u64 = 14u64;
            shadowmap_draw_3c1be0__gif_open(m, __t123, __t124, __t125)
        };
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0xff0000ff00080078u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 77u64;
            m.w_u64(__a, __v);
        }
        {
            let __t126 = (fp + 0);
            {
                let __a = __t126;
                let __v = (m.r_u32(__t126)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x37c007fc00au64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 9u64;
            m.w_u64(__a, __v);
        }
        {
            let __t127 = (fp + 0);
            {
                let __a = __t127;
                let __v = (m.r_u32(__t127)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x350u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 27u64;
            m.w_u64(__a, __v);
        }
        {
            let __t128 = (fp + 0);
            {
                let __a = __t128;
                let __v = (m.r_u32(__t128)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x80000000a1u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 67u64;
            m.w_u64(__a, __v);
        }
        {
            let __t129 = (fp + 0);
            {
                let __a = __t129;
                let __v = (m.r_u32(__t129)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x790000007000u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 25u64;
            m.w_u64(__a, __v);
        }
        {
            let __t130 = (fp + 0);
            {
                let __a = __t130;
                let __v = (m.r_u32(__t130)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x41efc00000000u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 80u64;
            m.w_u64(__a, __v);
        }
        {
            let __t131 = (fp + 0);
            {
                let __a = __t131;
                let __v = (m.r_u32(__t131)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 81u64;
            m.w_u64(__a, __v);
        }
        {
            let __t132 = (fp + 0);
            {
                let __a = __t132;
                let __v = (m.r_u32(__t132)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x1000000010u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 82u64;
            m.w_u64(__a, __v);
        }
        {
            let __t133 = (fp + 0);
            {
                let __a = __t133;
                let __v = (m.r_u32(__t133)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 83u64;
            m.w_u64(__a, __v);
        }
        {
            let __t134 = (fp + 0);
            {
                let __a = __t134;
                let __v = (m.r_u32(__t134)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t135: u32 = m.r_u32((fp + 0));
            let __t136: i32 = 0i32;
            shadowmap_draw_3c1be0__gif_close(m, __t135, __t136)
        };
        {
            let __t137: u32 = (fp + 0);
            let __t138: u64 = 0x1800000000000000u64;
            let __t139: u64 = 14u64;
            shadowmap_draw_3c1be0__gif_open(m, __t137, __t138, __t139)
        };
        {
            clut128 = 0x5669a0u32;
            cc = 0u32;
            'l0: loop {
                m.step();
                if !((cc < 64u32)) {
                    break;
                }
                n = ((cc ^ cc.wrapping_shr(1u32)) & 2u32);
                {
                    let __a = m.r_u32((fp + 0)) /* QWORD::I128 */;
                    let __v = m.r_u128(clut128.wrapping_add((cc ^ (n | n.wrapping_shl(1u32))).wrapping_mul(0x10)));
                    m.w_u128(__a, __v);
                }
                {
                    let __t140 = (fp + 0);
                    {
                        let __a = __t140;
                        let __v = (m.r_u32(__t140)).wrapping_add(0x10);
                        m.w_u32(__a, __v);
                    }
                }
                cc = cc.wrapping_add(1u32);
            }
        }
        {
            let __t141: u32 = m.r_u32((fp + 0));
            let __t142: i32 = 0i32;
            shadowmap_draw_3c1be0__gif_close(m, __t141, __t142)
        };
        {
            let __t143: u32 = (fp + 0);
            let __t144: u64 = 0x1000000000000000u64;
            let __t145: u64 = 14u64;
            shadowmap_draw_3c1be0__gif_open(m, __t143, __t144, __t145)
        };
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 63u64;
            m.w_u64(__a, __v);
        }
        {
            let __t146 = (fp + 0);
            {
                let __a = __t146;
                let __v = (m.r_u32(__t146)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x31001u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 72u64;
            m.w_u64(__a, __v);
        }
        {
            let __t147 = (fp + 0);
            {
                let __a = __t147;
                let __v = (m.r_u32(__t147)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0x2003df8e65b20f00u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 7u64;
            m.w_u64(__a, __v);
        }
        {
            let __t148 = (fp + 0);
            {
                let __a = __t148;
                let __v = (m.r_u32(__t148)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 97u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 21u64;
            m.w_u64(__a, __v);
        }
        {
            let __t149 = (fp + 0);
            {
                let __a = __t149;
                let __v = (m.r_u32(__t149)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 6u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 0u64;
            m.w_u64(__a, __v);
        }
        {
            let __t150 = (fp + 0);
            {
                let __a = __t150;
                let __v = (m.r_u32(__t150)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            x_2 = 0u32;
            'l0: loop {
                m.step();
                if !((x_2 < 0x200u32)) {
                    break;
                }
                {
                    let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                    let __v = (((x_2 as u64) | (x_2.wrapping_add(31u32) as u64).wrapping_shl(16u32)) | 0xdf000000000000u64);
                    m.w_u64(__a, __v);
                }
                {
                    let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                    let __v = 65u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __t151 = (fp + 0);
                    {
                        let __a = __t151;
                        let __v = (m.r_u32(__t151)).wrapping_add(0x10);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                    let __v = 0x80008u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                    let __v = 3u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __t152 = (fp + 0);
                    {
                        let __a = __t152;
                        let __v = (m.r_u32(__t152)).wrapping_add(0x10);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                    let __v = 0xffff79007000u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                    let __v = 13u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __t153 = (fp + 0);
                    {
                        let __a = __t153;
                        let __v = (m.r_u32(__t153)).wrapping_add(0x10);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                    let __v = 0xe082008u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                    let __v = 3u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __t154 = (fp + 0);
                    {
                        let __a = __t154;
                        let __v = (m.r_u32(__t154)).wrapping_add(0x10);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                    let __v = 0xffff87009000u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                    let __v = 5u64;
                    m.w_u64(__a, __v);
                }
                {
                    let __t155 = (fp + 0);
                    {
                        let __a = __t155;
                        let __v = (m.r_u32(__t155)).wrapping_add(0x10);
                        m.w_u32(__a, __v);
                    }
                }
                x_2 = x_2.wrapping_add(32u32);
            }
        }
        {
            let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
            let __v = 0xdf000001ff0000u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
            let __v = 65u64;
            m.w_u64(__a, __v);
        }
        {
            let __t156 = (fp + 0);
            {
                let __a = __t156;
                let __v = (m.r_u32(__t156)).wrapping_add(0x10);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t157: u32 = m.r_u32((fp + 0));
            let __t158: i32 = 1i32;
            shadowmap_draw_3c1be0__gif_close(m, __t157, __t158)
        };
        {
            let __t159: u32 = m.r_u32((fp + 0));
            shadowmap_draw_3c1be0__vif_close(m, __t159)
        };
        {
            let __t160: u32 = m.r_u32((fp + 0));
            shadowmap_draw_3c1be0__dma_close(m, __t160)
        };
    }
    {
        let __t161: u32 = (fp + 0);
        let __t162: u32 = 0x10000000u32;
        shadowmap_draw_3c1be0__dma_open(m, __t161, __t162)
    };
    {
        let __t163: u32 = (fp + 0);
        shadowmap_draw_3c1be0__vif_open(m, __t163)
    };
    {
        let __t164: u32 = (fp + 0);
        let __t165: u64 = 0x1000000000000000u64;
        let __t166: u64 = 14u64;
        shadowmap_draw_3c1be0__gif_open(m, __t164, __t165, __t166)
    };
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x790000007000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 24u64;
        m.w_u64(__a, __v);
    }
    {
        let __t167 = (fp + 0);
        {
            let __a = __t167;
            let __v = (m.r_u32(__t167)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 1u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 26u64;
        m.w_u64(__a, __v);
    }
    {
        let __t168 = (fp + 0);
        {
            let __a = __t168;
            let __v = (m.r_u32(__t168)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x31001u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 71u64;
        m.w_u64(__a, __v);
    }
    {
        let __t169 = (fp + 0);
        {
            let __a = __t169;
            let __v = (m.r_u32(__t169)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 20u64;
        m.w_u64(__a, __v);
    }
    {
        let __t170 = (fp + 0);
        {
            let __a = __t170;
            let __v = (m.r_u32(__t170)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0xff00000000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 59u64;
        m.w_u64(__a, __v);
    }
    {
        let __t171 = (fp + 0);
        {
            let __a = __t171;
            let __v = (m.r_u32(__t171)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0xea4220f00u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 6u64;
        m.w_u64(__a, __v);
    }
    {
        let __t172 = (fp + 0);
        {
            let __a = __t172;
            let __v = (m.r_u32(__t172)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x3fff02080078u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 76u64;
        m.w_u64(__a, __v);
    }
    {
        let __t173 = (fp + 0);
        {
            let __a = __t173;
            let __v = (m.r_u32(__t173)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 5u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 8u64;
        m.w_u64(__a, __v);
    }
    {
        let __t174 = (fp + 0);
        {
            let __a = __t174;
            let __v = (m.r_u32(__t174)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x116u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __t175 = (fp + 0);
        {
            let __a = __t175;
            let __v = (m.r_u32(__t175)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        x_3 = 0u32;
        'l0: loop {
            m.step();
            if !((x_3 < 0x200u32)) {
                break;
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = (((x_3 as u64) | (x_3.wrapping_add(31u32) as u64).wrapping_shl(16u32)) | 0x1bf000000000000u64);
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 64u64;
                m.w_u64(__a, __v);
            }
            {
                let __t176 = (fp + 0);
                {
                    let __a = __t176;
                    let __v = (m.r_u32(__t176)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0x80008u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 3u64;
                m.w_u64(__a, __v);
            }
            {
                let __t177 = (fp + 0);
                {
                    let __a = __t177;
                    let __v = (m.r_u32(__t177)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0x79007080u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 13u64;
                m.w_u64(__a, __v);
            }
            {
                let __t178 = (fp + 0);
                {
                    let __a = __t178;
                    let __v = (m.r_u32(__t178)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0x1c082008u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 3u64;
                m.w_u64(__a, __v);
            }
            {
                let __t179 = (fp + 0);
                {
                    let __a = __t179;
                    let __v = (m.r_u32(__t179)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0x95009080u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 5u64;
                m.w_u64(__a, __v);
            }
            {
                let __t180 = (fp + 0);
                {
                    let __a = __t180;
                    let __v = (m.r_u32(__t180)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            x_3 = x_3.wrapping_add(32u32);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 97u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 20u64;
        m.w_u64(__a, __v);
    }
    {
        let __t181 = (fp + 0);
        {
            let __a = __t181;
            let __v = (m.r_u32(__t181)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x41efc00000000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 80u64;
        m.w_u64(__a, __v);
    }
    {
        let __t182 = (fp + 0);
        {
            let __a = __t182;
            let __v = (m.r_u32(__t182)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 81u64;
        m.w_u64(__a, __v);
    }
    {
        let __t183 = (fp + 0);
        {
            let __a = __t183;
            let __v = (m.r_u32(__t183)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x1000000010u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 82u64;
        m.w_u64(__a, __v);
    }
    {
        let __t184 = (fp + 0);
        {
            let __a = __t184;
            let __v = (m.r_u32(__t184)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 83u64;
        m.w_u64(__a, __v);
    }
    {
        let __t185 = (fp + 0);
        {
            let __a = __t185;
            let __v = (m.r_u32(__t185)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t186: u32 = m.r_u32((fp + 0));
        let __t187: i32 = 0i32;
        shadowmap_draw_3c1be0__gif_close(m, __t186, __t187)
    };
    {
        let __t188: u32 = (fp + 0);
        let __t189: u64 = 0x1800000000000000u64;
        let __t190: u64 = 14u64;
        shadowmap_draw_3c1be0__gif_open(m, __t188, __t189, __t190)
    };
    {
        clut128_2 = 0x5671a0u32;
        cc_2 = 0u32;
        'l0: loop {
            m.step();
            if !((cc_2 < 64u32)) {
                break;
            }
            n_2 = ((cc_2 ^ cc_2.wrapping_shr(1u32)) & 2u32);
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I128 */;
                let __v = m.r_u128(clut128_2.wrapping_add((cc_2 ^ (n_2 | n_2.wrapping_shl(1u32))).wrapping_mul(0x10)));
                m.w_u128(__a, __v);
            }
            {
                let __t191 = (fp + 0);
                {
                    let __a = __t191;
                    let __v = (m.r_u32(__t191)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            cc_2 = cc_2.wrapping_add(1u32);
        }
    }
    {
        let __t192: u32 = m.r_u32((fp + 0));
        let __t193: i32 = 0i32;
        shadowmap_draw_3c1be0__gif_close(m, __t192, __t193)
    };
    {
        let __t194: u32 = (fp + 0);
        let __t195: u64 = 0x1000000000000000u64;
        let __t196: u64 = 14u64;
        shadowmap_draw_3c1be0__gif_open(m, __t194, __t195, __t196)
    };
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 63u64;
        m.w_u64(__a, __v);
    }
    {
        let __t197 = (fp + 0);
        {
            let __a = __t197;
            let __v = (m.r_u32(__t197)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 1u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 26u64;
        m.w_u64(__a, __v);
    }
    {
        let __t198 = (fp + 0);
        {
            let __a = __t198;
            let __v = (m.r_u32(__t198)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = ({ let __a = (m.r_u32(0x4ec270u32.wrapping_add(0xc /* GS::p */))).wrapping_add(0x20); m.r_u64(__a) } | 0xff00000000000000u64);
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 76u64;
        m.w_u64(__a, __v);
    }
    {
        let __t199 = (fp + 0);
        {
            let __a = __t199;
            let __v = (m.r_u32(__t199)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x310000b0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 78u64;
        m.w_u64(__a, __v);
    }
    {
        let __t200 = (fp + 0);
        {
            let __a = __t200;
            let __v = (m.r_u32(__t200)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 8u64;
        m.w_u64(__a, __v);
    }
    {
        let __t201 = (fp + 0);
        {
            let __a = __t201;
            let __v = (m.r_u32(__t201)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x790000007000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 24u64;
        m.w_u64(__a, __v);
    }
    {
        let __t202 = (fp + 0);
        {
            let __a = __t202;
            let __v = (m.r_u32(__t202)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x2003df8665b20f00u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 6u64;
        m.w_u64(__a, __v);
    }
    {
        let __t203 = (fp + 0);
        {
            let __a = __t203;
            let __v = (m.r_u32(__t203)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 68u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 66u64;
        m.w_u64(__a, __v);
    }
    {
        let __t204 = (fp + 0);
        {
            let __a = __t204;
            let __v = (m.r_u32(__t204)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x31001u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 71u64;
        m.w_u64(__a, __v);
    }
    {
        let __t205 = (fp + 0);
        {
            let __a = __t205;
            let __v = (m.r_u32(__t205)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x156u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 0u64;
        m.w_u64(__a, __v);
    }
    {
        let __t206 = (fp + 0);
        {
            let __a = __t206;
            let __v = (m.r_u32(__t206)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = ((alpha as u64).wrapping_shl(24u32) | 0x808080u64);
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 1u64;
        m.w_u64(__a, __v);
    }
    {
        let __t207 = (fp + 0);
        {
            let __a = __t207;
            let __v = (m.r_u32(__t207)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        x_4 = 0u32;
        'l0: loop {
            m.step();
            if !((x_4 < 0x200u32)) {
                break;
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = (((x_4 as u64) | (x_4.wrapping_add(31u32) as u64).wrapping_shl(16u32)) | 0xdf000000000000u64);
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 64u64;
                m.w_u64(__a, __v);
            }
            {
                let __t208 = (fp + 0);
                {
                    let __a = __t208;
                    let __v = (m.r_u32(__t208)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0x80008u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 3u64;
                m.w_u64(__a, __v);
            }
            {
                let __t209 = (fp + 0);
                {
                    let __a = __t209;
                    let __v = (m.r_u32(__t209)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0xffff79007000u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 13u64;
                m.w_u64(__a, __v);
            }
            {
                let __t210 = (fp + 0);
                {
                    let __a = __t210;
                    let __v = (m.r_u32(__t210)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0xe082008u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 3u64;
                m.w_u64(__a, __v);
            }
            {
                let __t211 = (fp + 0);
                {
                    let __a = __t211;
                    let __v = (m.r_u32(__t211)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
                let __v = 0xffff87009000u64;
                m.w_u64(__a, __v);
            }
            {
                let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
                let __v = 5u64;
                m.w_u64(__a, __v);
            }
            {
                let __t212 = (fp + 0);
                {
                    let __a = __t212;
                    let __v = (m.r_u32(__t212)).wrapping_add(0x10);
                    m.w_u32(__a, __v);
                }
            }
            x_4 = x_4.wrapping_add(32u32);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0xdf000001ff0000u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 64u64;
        m.w_u64(__a, __v);
    }
    {
        let __t213 = (fp + 0);
        {
            let __a = __t213;
            let __v = (m.r_u32(__t213)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = { let __a = (m.r_u32(0x4ec270u32.wrapping_add(0xc /* GS::p */))).wrapping_add(0x40); m.r_u64(__a) };
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 24u64;
        m.w_u64(__a, __v);
    }
    {
        let __t214 = (fp + 0);
        {
            let __a = __t214;
            let __v = (m.r_u32(__t214)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = { let __a = (m.r_u32(0x4ec270u32.wrapping_add(0xc /* GS::p */))).wrapping_add(0x20); m.r_u64(__a) };
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 76u64;
        m.w_u64(__a, __v);
    }
    {
        let __t215 = (fp + 0);
        {
            let __a = __t215;
            let __v = (m.r_u32(__t215)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I64 */;
        let __v = 0x517fdu64;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I64 */).wrapping_add(8);
        let __v = 71u64;
        m.w_u64(__a, __v);
    }
    {
        let __t216 = (fp + 0);
        {
            let __a = __t216;
            let __v = (m.r_u32(__t216)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t217: u32 = m.r_u32((fp + 0));
        let __t218: i32 = 1i32;
        shadowmap_draw_3c1be0__gif_close(m, __t217, __t218)
    };
    {
        let __t219: u32 = m.r_u32((fp + 0));
        shadowmap_draw_3c1be0__vif_close(m, __t219)
    };
    {
        let __t220: u32 = m.r_u32((fp + 0));
        shadowmap_draw_3c1be0__dma_close(m, __t220)
    };
    {
        pEnd = m.r_u32((fp + 0));
        {
            let __t221: u32 = (fp + 0);
            let __t222: u32 = 0x70000000u32;
            shadowmap_draw_3c1be0__dma_open(m, __t221, __t222)
        };
        {
            let __a = 0x4ecd3cu32;
            let __v = m.r_u32((fp + 0));
            m.w_u32(__a, __v);
        }
        {
            let __t223: u32 = 0x4ec4f0u32;
            let __t224: u32 = pTop;
            let __t225: u32 = pEnd;
            let __t226: u32 = 5u32;
            {
            let _ = m.call(0x21ec20, &[rt::sx(__t223), rt::sx(__t224), rt::sx(__t225), rt::sx(__t226)], &[]);
        }
        };
    }
    {
        let __a = (fp + 0);
        let __v = (((m.r_u32(0x4ecd3cu32) as u32).wrapping_add(15u32) & 0xfffffff0u32) as u32);
        m.w_u32(__a, __v);
    }
    pTop2 = m.r_u32((fp + 0));
    {
        let __t227: u32 = (fp + 0);
        let __t228: u32 = 0x10000000u32;
        let __t229: u32 = 0x11000000u32;
        let __t230: u32 = 0u32;
        shadowmap_draw_3c1be0__dma_open4(m, __t227, __t228, __t229, __t230)
    };
    {
        let __a = m.r_u32((fp + 0)) /* QWORD::I32 */;
        let __v = 0x3000288u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(4);
        let __v = 0x20000b0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(8);
        let __v = 0x1000404u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32((fp + 0)) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __t231 = (fp + 0);
        {
            let __a = __t231;
            let __v = (m.r_u32(__t231)).wrapping_add(0x10);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t232: u32 = m.r_u32((fp + 0));
        shadowmap_draw_3c1be0__dma_close(m, __t232)
    };
    {
        pEnd_2 = m.r_u32((fp + 0));
        {
            let __t233: u32 = (fp + 0);
            let __t234: u32 = 0x70000000u32;
            let __t235: u32 = 0x11000000u32;
            let __t236: u32 = 0u32;
            shadowmap_draw_3c1be0__dma_open4(m, __t233, __t234, __t235, __t236)
        };
        {
            let __a = 0x4ecd3cu32;
            let __v = m.r_u32((fp + 0));
            m.w_u32(__a, __v);
        }
        {
            let __t237: u32 = 0x4ec4f0u32;
            let __t238: u32 = pTop2;
            let __t239: u32 = pEnd_2;
            let __t240: u32 = 7u32;
            {
            let _ = m.call(0x21ec20, &[rt::sx(__t237), rt::sx(__t238), rt::sx(__t239), rt::sx(__t240)], &[]);
        }
        };
    }
    m.leave(fp);
}

fn shadowmap_draw_3c1be0__vif_open_in(m: &mut Mem<'_>, mut p: u32) {
    {
        let __a = p;
        let __v = (m.r_u32(p)).wrapping_sub(0x10);
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x4b1f60u32;
        let __v = m.r_u32(p);
        m.w_u32(__a, __v);
    }
    {
        let __a = p;
        let __v = (m.r_u32(p)).wrapping_add(0x10);
        m.w_u32(__a, __v);
    }
}

fn shadowmap_draw_3c1be0__vif_open(m: &mut Mem<'_>, mut p: u32) {
    {
        let __a = m.r_u32(p) /* QWORD::I32 */;
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(4);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(8);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x4b1f60u32;
        let __v = m.r_u32(p);
        m.w_u32(__a, __v);
    }
    {
        let __a = p;
        let __v = (m.r_u32(p)).wrapping_add(0x10);
        m.w_u32(__a, __v);
    }
}

fn shadowmap_draw_3c1be0__vif_close(m: &mut Mem<'_>, mut p: u32) {
    {
        let __a = (m.r_u32(0x4b1f60u32) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = (((p.wrapping_sub(m.r_u32(0x4b1f60u32)) as i32 / 16).wrapping_sub(1i32) | 0x50000000i32) as u32);
        m.w_u32(__a, __v);
    }
}

/// `sceVu0CopyVector`: retail inline assembly, ported in `vu0lib`.
fn shadowmap_draw_3c1be0__scevu0copyvector(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

fn shadowmap_draw_3c1be0__gif_open(m: &mut Mem<'_>, mut p: u32, mut tag: u64, mut regs: u64) {
    {
        let __a = m.r_u32(p) /* QWORD::I64 */;
        let __v = tag;
        m.w_u64(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I64 */).wrapping_add(8);
        let __v = regs;
        m.w_u64(__a, __v);
    }
    {
        let __a = 0x4b1f64u32;
        let __v = m.r_u32(p);
        m.w_u32(__a, __v);
    }
    {
        let __a = p;
        let __v = (m.r_u32(p)).wrapping_add(0x10);
        m.w_u32(__a, __v);
    }
}

fn shadowmap_draw_3c1be0__gif_close(m: &mut Mem<'_>, mut p: u32, mut eop: i32) {
    let mut nloop: u16 = 0u16;
    let mut flg: u32 = 0u32;
    let mut nreg: u32 = 0u32;
    flg = (({ let __a = (m.r_u32(0x4b1f64u32) /* QWORD::I32 */).wrapping_add(4); m.r_u32(__a) }).wrapping_shr(26u32) & 3u32);
    nreg = (({ let __a = (m.r_u32(0x4b1f64u32) /* QWORD::I32 */).wrapping_add(4); m.r_u32(__a) }).wrapping_shr(28u32) & 15u32);
    's0: {
        match flg {
            0u32 | 2u32 => {
                nloop = ((p.wrapping_sub(m.r_u32(0x4b1f64u32)) as i32 / 16).wrapping_sub(1i32) as u16);
            }
            1u32 => {
                nloop = (rt::div_u32((((p.wrapping_sub(m.r_u32(0x4b1f64u32)) as i32 / 16).wrapping_sub(1i32)).wrapping_mul(2i32) as u32), nreg) as u16);
            }
            _ => {}
        }
    }
    {
        let __a = m.r_u32(0x4b1f64u32) /* QWORD::I16 */;
        let __v = (((nloop as i32) | eop.wrapping_shl(15u32)) as u16);
        m.w_u16(__a, __v);
    }
}

fn shadowmap_draw_3c1be0__dma_open4(m: &mut Mem<'_>, mut p: u32, mut id: u32, mut w2: u32, mut w3: u32) {
    {
        let __a = m.r_u32(p) /* QWORD::I32 */;
        let __v = id;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(4);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(8);
        let __v = w2;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = w3;
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x4b1f5cu32;
        let __v = m.r_u32(p);
        m.w_u32(__a, __v);
    }
    {
        let __a = p;
        let __v = (m.r_u32(p)).wrapping_add(0x10);
        m.w_u32(__a, __v);
    }
}

fn shadowmap_draw_3c1be0__dma_open(m: &mut Mem<'_>, mut p: u32, mut id: u32) {
    {
        let __a = m.r_u32(p) /* QWORD::I32 */;
        let __v = id;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(4);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(8);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(p) /* QWORD::I32 */).wrapping_add(0xc);
        let __v = 0u32;
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x4b1f5cu32;
        let __v = m.r_u32(p);
        m.w_u32(__a, __v);
    }
    {
        let __a = p;
        let __v = (m.r_u32(p)).wrapping_add(0x10);
        m.w_u32(__a, __v);
    }
}

fn shadowmap_draw_3c1be0__dma_close(m: &mut Mem<'_>, mut p: u32) {
    {
        let __a = m.r_u32(0x4b1f5cu32) /* QWORD::I16 */;
        let __v = ((p.wrapping_sub(m.r_u32(0x4b1f5cu32)) as i32 / 16).wrapping_sub(1i32) as u16);
        m.w_u16(__a, __v);
    }
}

/// `Vu0ViewClipFlag5`: retail inline assembly, ported in `vu0lib`.
fn shadowmap_draw_3c1be0__vu0viewclipflag5(m: &mut Mem<'_>, p0: u32, p1: u32) -> i32 {
    crate::vu0lib::vu0_view_clip_flag(m, p0, p1)
}

pub(super) fn run_3c1be0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        shadowmap_draw_3c1be0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as u32);
        (0, Ps2F32::ZERO)
    }
}

