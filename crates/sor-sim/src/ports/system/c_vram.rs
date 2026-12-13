//! Draft translations of `c_vram` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Mapping_oim_clut` at `0x12e850` (444 bytes), from `c_vram/12e850_Mapping_oim_clut.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mapping_oim_clut_12e850(
    g: &mut dyn Guest,
    image_adrs: u32,
    v_adrs: u32,
    num: u32,
    mode: u32,
) {
    let mut m = Mem::new(g);
    mapping_oim_clut_12e850_body(&mut m, image_adrs, v_adrs, num, mode)
}

fn mapping_oim_clut_12e850_body(
    m: &mut Mem<'_>,
    mut image_adrs: u32,
    mut v_adrs: u32,
    mut num: u32,
    mut mode: u32,
) {
    let mut i: u32 = 0u32;
    let mut clut_adr: u32 = 0u32;
    let mut ofs: u32 = 0u32;
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < num) {
            break;
        }
        if (mode != 0) {
            let _ = {
                let __t1: u32 = 0x4be200u32;
                let __t2: i16 = (v_adrs as i16);
                let __t3: i16 = 1i16;
                let __t4: i16 = 0i16;
                let __t5: i16 = 0i16;
                let __t6: i16 = 0i16;
                let __t7: i16 = 16i16;
                let __t8: i16 = 16i16;
                (m.call(
                    0x1014e0,
                    &[
                        rt::sx(__t1),
                        __t2 as i64 as u64,
                        __t3 as i64 as u64,
                        __t4 as i64 as u64,
                        __t5 as i64 as u64,
                        __t6 as i64 as u64,
                        __t7 as i64 as u64,
                        __t8 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            clut_adr = {
                let __t9: u16 = (v_adrs as u16);
                let __t10: u32 = 1u32;
                mapping_oim_clut_12e850__clut_adr8(m, __t9, __t10)
            };
            v_adrs = ((clut_adr as u16) as u32);
        } else {
            let _ = {
                let __t11: u32 = 0x4be200u32;
                let __t12: i16 = (v_adrs as i16);
                let __t13: i16 = 1i16;
                let __t14: i16 = 0i16;
                let __t15: i16 = 0i16;
                let __t16: i16 = 0i16;
                let __t17: i16 = 8i16;
                let __t18: i16 = 2i16;
                (m.call(
                    0x1014e0,
                    &[
                        rt::sx(__t11),
                        __t12 as i64 as u64,
                        __t13 as i64 as u64,
                        __t14 as i64 as u64,
                        __t15 as i64 as u64,
                        __t16 as i64 as u64,
                        __t17 as i64 as u64,
                        __t18 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            };
            v_adrs = ({
                let __t19: u16 = (v_adrs as u16);
                let __t20: u32 = 1u32;
                mapping_oim_clut_12e850__clut_adr4(m, __t19, __t20)
            } as u32);
        }
        let _ = {
            let __t21: i32 = 0i32;
            (m.call(0x10ef60, &[__t21 as i64 as u64], &[]).0 as i32)
        };
        let _ = {
            let __t22: i32 = 0i32;
            let __t23: i32 = 0i32;
            (m.call(0x1011c8, &[__t22 as i64 as u64, __t23 as i64 as u64], &[])
                .0 as i32)
        };
        let _ = {
            let __t24: u32 = 0x4be200u32;
            let __t25: u32 = (image_adrs as u32);
            (m.call(0x1016c8, &[rt::sx(__t24), rt::sx(__t25)], &[]).0 as i32)
        };
        image_adrs = image_adrs.wrapping_add(((if (mode != 0) { 0x400i32 } else { 64i32 }) as u32));
        i = i.wrapping_add(1u32);
    }
    let _ = {
        let __t26: i32 = 0i32;
        let __t27: i32 = 0i32;
        (m.call(0x1011c8, &[__t26 as i64 as u64, __t27 as i64 as u64], &[])
            .0 as i32)
    };
}

fn mapping_oim_clut_12e850__clut_adr8(m: &mut Mem<'_>, mut cbp: u16, mut ofs: u32) -> u32 {
    let mut clut_adr: u32 = 0u32;
    ofs = ofs.wrapping_shl(2u32);
    if ((cbp as i32) < 0x1da0i32) {
        ofs = ofs.wrapping_add((((cbp as i32) & 248i32).wrapping_shr(1u32) as u32));
        if (ofs >= 128u32) {
            clut_adr = ofs.wrapping_add(0x1d20u32);
        } else {
            clut_adr = (ofs.wrapping_shl(1u32) & 0xfff8u32).wrapping_add(0x1d04u32);
        }
    } else {
        clut_adr = (cbp as u32).wrapping_add(ofs);
    }
    return clut_adr;
}

fn mapping_oim_clut_12e850__clut_adr4(m: &mut Mem<'_>, mut cbp: u16, mut ofs: u32) -> u16 {
    if ((cbp as i32) < 0x1da0i32) {
        ofs = ofs.wrapping_add(
            ((((cbp as i32) & 248i32).wrapping_shr(1u32) | ((cbp as i32) & 3i32)) as u32),
        );
        if (ofs >= 128u32) {
            return (ofs.wrapping_add(0x1d20u32) as u16);
        }
        return (((ofs.wrapping_shl(1u32) & 0xfff8u32).wrapping_add(0x1d04u32))
            .wrapping_add((ofs & 3u32)) as u16);
    }
    return ((cbp as u32).wrapping_add(ofs) as u16);
}

pub(super) fn run_12e850(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        mapping_oim_clut_12e850_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classVRAM::tex_trans_set` at `0x12ebc0` (588 bytes), from `c_vram/12ebc0_tex_trans_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn tex_trans_set_12ebc0(
    g: &mut dyn Guest,
    this: u32,
    pFi: u32,
    pTi: u32,
    pPixcel_data: u32,
) -> u32 {
    let mut m = Mem::new(g);
    tex_trans_set_12ebc0_body(&mut m, this, pFi, pTi, pPixcel_data)
}

fn tex_trans_set_12ebc0_body(
    m: &mut Mem<'_>,
    this: u32,
    mut pFi: u32,
    mut pTi: u32,
    mut pPixcel_data: u32,
) -> u32 {
    let mut pTtrwk: u32 = 0u32;
    let mut v_adrs: u32 = 0u32;
    let mut width: u32 = 0u32;
    let mut height: u32 = 0u32;
    let mut pPixcel: u32 = 0u32;
    let mut nTrans: u32 = 0u32;
    let mut pTi_head: u32 = 0u32;
    let mut kind: u32 = 0u32;
    let mut p: u32 = 0u32;
    pPixcel = (pPixcel_data as u32);
    v_adrs = (m.r_u16(pTi.wrapping_add(off!(TEX_INFO, Pix_adr))) as u32);
    width = (1i32.wrapping_shl((m.r_u8(pTi.wrapping_add(off!(TEX_INFO, Width))) as u32)) as u32);
    height = (1i32.wrapping_shl((m.r_u8(pTi.wrapping_add(off!(TEX_INFO, Height))) as u32)) as u32);
    nTrans = width.wrapping_mul(height);
    's0: {
        match (m.r_u8(pTi.wrapping_add(off!(TEX_INFO, Psm))) as i32) {
            0i32 => {
                nTrans = nTrans.wrapping_mul(4u32);
            }
            1i32 => {
                nTrans = nTrans.wrapping_mul(3u32);
            }
            2i32 | 10i32 => {
                nTrans = nTrans.wrapping_mul(2u32);
            }
            19i32 | 27i32 => {}
            20i32 | 36i32 | 44i32 => {
                nTrans = (nTrans.wrapping_add(1u32)).wrapping_shr(1u32);
            }
            _ => {
                return 0u32;
            }
        }
    }
    nTrans = (nTrans.wrapping_add(15u32)).wrapping_shr(4u32);
    if !({
        pTtrwk = {
            let __t1: u32 = this;
            let __t2: u32 = 1u32;
            (m.call(0x12f040, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
        };
        let __t3: u32 = pTtrwk;
        __t3
    } != 0)
    {
        return 0u32;
    }
    {
        pTi_head = m.r_u32(pTi.wrapping_add(off!(TEX_INFO, pTi_head)));
        kind = ((m.r_u8(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, Group))) as i32).wrapping_add(
            ((m.r_u8(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, Type))) as i32)
                .wrapping_shl(16u32))
            .wrapping_add(
                (m.r_u8(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, Id))) as i32).wrapping_shl(8u32),
            ),
        ) as u32);
        p = pTtrwk;
        'l0: loop {
            m.step();
            if !(p != 0) {
                break;
            }
            m.w_u32(p.wrapping_add(off!(_TEX_TRANS_WK, kind)), kind);
            p = m.r_u32(p.wrapping_add(off!(_TEX_TRANS_WK, pNext)));
        }
    }
    m.w_u64(
        pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_cmd)), /* QWORD::I64 */
        0x10000006u64,
    );
    m.w_u64(
        (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_cmd))/* QWORD::I64 */).wrapping_add(8),
        0u64,
    );
    let _ = {
        let __t4: u32 = pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, loadimage));
        let __t5: i16 = (v_adrs as i16);
        let __t6: i16 = ((width.wrapping_add(63u32)).wrapping_shr(6u32) as i16);
        let __t7: i16 = (m.r_u8(pTi.wrapping_add(off!(TEX_INFO, Psm))) as i16);
        let __t8: i16 = 0i16;
        let __t9: i16 = 0i16;
        let __t10: i16 = (width as i16);
        let __t11: i16 = (height as i16);
        (m.call(
            0x1014e0,
            &[
                rt::sx(__t4),
                __t5 as i64 as u64,
                __t6 as i64 as u64,
                __t7 as i64 as u64,
                __t8 as i64 as u64,
                __t9 as i64 as u64,
                __t10 as i64 as u64,
                __t11 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    m.w_u64(
        pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_ref)), /* QWORD::I64 */
        (((nTrans as u64) | 0x30000000u64)
            | (((pPixcel as u32) & 0xfffffffu32) as u64).wrapping_shl(32u32)),
    );
    m.w_u64(
        (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_ref))/* QWORD::I64 */).wrapping_add(8),
        0u64,
    );
    {
        let __a = pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext));
        let __v = m.r_u32(pFi.wrapping_add(off!(FRAME_INFO, pTex_trans_top)));
        m.w_u32(__a, __v);
    }
    m.w_u32(pFi.wrapping_add(off!(FRAME_INFO, pTex_trans_top)), pTtrwk);
    if !(m.r_u32(pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext))) != 0) {
        m.w_u64(
            pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next)), /* QWORD::I64 */
            0x78000000u64,
        );
        m.w_u64(
            (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next))/* QWORD::I64 */).wrapping_add(8),
            0u64,
        );
    } else {
        {
            let __a = pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next)) /* QWORD::I64 */;
            let __v = (((((m.r_u32(pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext))))
                .wrapping_add(off!(_TEX_TRANS_WK, dma_cmd)) as u32)
                & 0xfffffffu32) as u64)
                .wrapping_shl(32u32)
                | 0x20000000u64);
            m.w_u64(__a, __v);
        }
        m.w_u64(
            (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next))/* QWORD::I64 */).wrapping_add(8),
            0u64,
        );
    }
    let _ = {
        let __t12: i32 = 0i32;
        (m.call(0x10ef60, &[__t12 as i64 as u64], &[]).0 as i32)
    };
    return 1u32;
}

pub(super) fn run_12ebc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(tex_trans_set_12ebc0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::FRAME_INFO, pTex_trans_top) == 0x34);
    assert!(core::mem::offset_of!(sor_types::TEX_INFO, Height) == 0xc);
    assert!(core::mem::offset_of!(sor_types::TEX_INFO, Pix_adr) == 0x8);
    assert!(core::mem::offset_of!(sor_types::TEX_INFO, Psm) == 0xa);
    assert!(core::mem::offset_of!(sor_types::TEX_INFO, Width) == 0xb);
    assert!(core::mem::offset_of!(sor_types::TEX_INFO, pTi_head) == 0x14);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Group) == 0x0);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Id) == 0x1);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Type) == 0x2);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, dma_cmd) == 0x10);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, dma_next) == 0x90);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, dma_ref) == 0x80);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, kind) == 0x4);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, loadimage) == 0x20);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, pNext) == 0x0);
};

/// `classVRAM::tex_trans_set` at `0x12ee10` (548 bytes), from `c_vram/12ee10_tex_trans_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn tex_trans_set_12ee10(g: &mut dyn Guest, this: u32, pFi: u32, pTi_head: u32) -> u32 {
    let mut m = Mem::new(g);
    tex_trans_set_12ee10_body(&mut m, this, pFi, pTi_head)
}

fn tex_trans_set_12ee10_body(m: &mut Mem<'_>, this: u32, mut pFi: u32, mut pTi_head: u32) -> u32 {
    let mut pTtrwk: u32 = 0u32;
    let mut pTtrwk_top: u32 = 0u32;
    let mut v_adrs: u32 = 0u32;
    let mut pPixcel: u32 = 0u32;
    let mut nPage: u32 = 0u32;
    let mut n: u32 = 0u32;
    let mut kind: u32 = 0u32;
    nPage = m.r_u32(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, Tex_page_num)));
    pPixcel = m.r_u32(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, pPix_image)));
    v_adrs = ({
        let __a = (m.r_u32(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, pTex_info))))
            .wrapping_add(off!(TEX_INFO, Pix_adr));
        m.r_u16(__a)
    } as u32);
    if !({
        pTtrwk = {
            let __t1: u32 = this;
            let __t2: u32 = rt::div_u32(nPage.wrapping_add(62u32), 63u32);
            (m.call(0x12f040, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
        };
        let __t3: u32 = pTtrwk;
        __t3
    } != 0)
    {
        return 0u32;
    }
    kind = ((m.r_u8(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, Group))) as i32).wrapping_add(
        ((m.r_u8(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, Type))) as i32).wrapping_shl(16u32))
            .wrapping_add(
                (m.r_u8(pTi_head.wrapping_add(off!(_TEX_INFO_HEAD, Id))) as i32).wrapping_shl(8u32),
            ),
    ) as u32);
    pTtrwk_top = pTtrwk;
    'l0: loop {
        m.step();
        if !(pTtrwk_top != 0) {
            break;
        }
        m.w_u32(pTtrwk_top.wrapping_add(off!(_TEX_TRANS_WK, kind)), kind);
        pTtrwk_top = m.r_u32(pTtrwk_top.wrapping_add(off!(_TEX_TRANS_WK, pNext)));
    }
    pTtrwk_top = pTtrwk;
    'l0: loop {
        m.step();
        if (nPage > 63u32) {
            n = 63u32;
        } else {
            n = nPage;
        }
        m.w_u64(
            pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_cmd)), /* QWORD::I64 */
            0x10000006u64,
        );
        m.w_u64(
            (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_cmd))/* QWORD::I64 */).wrapping_add(8),
            0u64,
        );
        let _ = {
            let __t4: u32 = pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, loadimage));
            let __t5: i16 = (v_adrs as i16);
            let __t6: i16 = 1i16;
            let __t7: i16 = 0i16;
            let __t8: i16 = 0i16;
            let __t9: i16 = 0i16;
            let __t10: i16 = 64i16;
            let __t11: i16 = (n.wrapping_mul(32u32) as i16);
            (m.call(
                0x1014e0,
                &[
                    rt::sx(__t4),
                    __t5 as i64 as u64,
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                    __t9 as i64 as u64,
                    __t10 as i64 as u64,
                    __t11 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        m.w_u64(
            pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_ref)), /* QWORD::I64 */
            ((((pPixcel as u32) & 0xfffffffu32) as u64).wrapping_shl(32u32)
                | (((n.wrapping_mul(0x2000u32)).wrapping_shr(4u32) as u64) | 0x30000000u64)),
        );
        m.w_u64(
            (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_ref))/* QWORD::I64 */).wrapping_add(8),
            0u64,
        );
        if !(m.r_u32(pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext))) != 0) {
            break 'l0;
        }
        {
            let __a = pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next)) /* QWORD::I64 */;
            let __v = (((((m.r_u32(pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext))))
                .wrapping_add(off!(_TEX_TRANS_WK, dma_cmd)) as u32)
                & 0xfffffffu32) as u64)
                .wrapping_shl(32u32)
                | 0x20000000u64);
            m.w_u64(__a, __v);
        }
        v_adrs = v_adrs.wrapping_add(n.wrapping_mul(32u32));
        pPixcel = pPixcel.wrapping_add(n.wrapping_mul(0x2000u32));
        m.w_u64(
            (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next))/* QWORD::I64 */).wrapping_add(8),
            0u64,
        );
        pTtrwk = m.r_u32(pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext)));
        nPage = nPage.wrapping_sub(n);
    }
    {
        let __a = pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext));
        let __v = m.r_u32(pFi.wrapping_add(off!(FRAME_INFO, pTex_trans_top)));
        m.w_u32(__a, __v);
    }
    m.w_u32(
        pFi.wrapping_add(off!(FRAME_INFO, pTex_trans_top)),
        pTtrwk_top,
    );
    if !(m.r_u32(pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext))) != 0) {
        m.w_u64(
            pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next)), /* QWORD::I64 */
            0x78000000u64,
        );
        m.w_u64(
            (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next))/* QWORD::I64 */).wrapping_add(8),
            0u64,
        );
    } else {
        {
            let __a = pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next)) /* QWORD::I64 */;
            let __v = (((((m.r_u32(pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, pNext))))
                .wrapping_add(off!(_TEX_TRANS_WK, dma_cmd)) as u32)
                & 0xfffffffu32) as u64)
                .wrapping_shl(32u32)
                | 0x20000000u64);
            m.w_u64(__a, __v);
        }
        m.w_u64(
            (pTtrwk.wrapping_add(off!(_TEX_TRANS_WK, dma_next))/* QWORD::I64 */).wrapping_add(8),
            0u64,
        );
    }
    let _ = {
        let __t12: i32 = 0i32;
        (m.call(0x10ef60, &[__t12 as i64 as u64], &[]).0 as i32)
    };
    return 1u32;
}

pub(super) fn run_12ee10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(tex_trans_set_12ee10_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::FRAME_INFO, pTex_trans_top) == 0x34);
    assert!(core::mem::offset_of!(sor_types::TEX_INFO, Pix_adr) == 0x8);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Group) == 0x0);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Id) == 0x1);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Tex_page_num) == 0xc);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Type) == 0x2);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, pPix_image) == 0x8);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, pTex_info) == 0x10);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, dma_cmd) == 0x10);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, dma_next) == 0x90);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, dma_ref) == 0x80);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, kind) == 0x4);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, loadimage) == 0x20);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, pNext) == 0x0);
};

/// `classVRAM::init` at `0x1300f0` (596 bytes), from `c_vram/1300f0_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_1300f0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    init_1300f0_body(&mut m, this)
}

fn init_1300f0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x230);
    let mut i: u32 = 0u32;
    let _ = {
        let __t1: u32 = (fp + 0);
        let __t2: i32 = 0i32;
        let __t3: i32 = 0x200i32;
        let __t4: i32 = 224i32;
        let __t5: i32 = 2i32;
        let __t6: i32 = 49i32;
        let __t7: i32 = 1i32;
        (m.call(
            0x100e98,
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
        )
        .0 as i32)
    };
    let _ = {
        let __t8: i32 = 0i32;
        (m.call(0x10ef60, &[__t8 as i64 as u64], &[]).0 as i32)
    };
    let _ = {
        let __t9: i32 = 0i32;
        (m.call(0x101130, &[__t9 as i64 as u64], &[]).0 as i32)
    };
    let _ = {
        let __t10: u32 = (fp + 0).wrapping_add(0x50 /* DBUFF::giftag0 */);
        (m.call(0x100db0, &[rt::sx(__t10)], &[]).0 as i32)
    };
    let _ = {
        let __t11: i32 = 0i32;
        let __t12: i32 = 0i32;
        (m.call(0x1011c8, &[__t11 as i64 as u64, __t12 as i64 as u64], &[])
            .0 as i32)
    };
    let _ = {
        let __t13: u32 = (fp + 0).wrapping_add(0x140 /* DBUFF::giftag1 */);
        (m.call(0x100db0, &[rt::sx(__t13)], &[]).0 as i32)
    };
    let _ = {
        let __t14: i32 = 0i32;
        let __t15: i32 = 0i32;
        (m.call(0x1011c8, &[__t14 as i64 as u64, __t15 as i64 as u64], &[])
            .0 as i32)
    };
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 10u32) {
            break;
        }
        m.w_u8(
            ((this.wrapping_add(off!(classVRAM, mFrame_info_buf)))
                .wrapping_add(i.wrapping_mul(0x70)))
            .wrapping_add(off!(FRAME_INFO, Be_flg)),
            0u8,
        );
        i = i.wrapping_add(1u32);
    }
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 128u32) {
            break;
        }
        m.w_u16(
            ((this.wrapping_add(off!(classVRAM, mTex_info_head_buf)))
                .wrapping_add(i.wrapping_mul(0x18)))
            .wrapping_add(off!(_TEX_INFO_HEAD, Attribute)),
            0u16,
        );
        i = i.wrapping_add(1u32);
    }
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 128u32) {
            break;
        }
        m.w_u8(
            ((this.wrapping_add(off!(classVRAM, mTex_info_buf)))
                .wrapping_add(i.wrapping_mul(0x18)))
            .wrapping_add(off!(TEX_INFO, Attribute)),
            0u8,
        );
        i = i.wrapping_add(1u32);
    }
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 47u32) {
            break;
        }
        m.w_u32(
            ((this.wrapping_add(off!(classVRAM, mTex_trans_wk)))
                .wrapping_add(i.wrapping_mul(0xa0)))
            .wrapping_add(off!(_TEX_TRANS_WK, pNext)),
            (this.wrapping_add(off!(classVRAM, mTex_trans_wk)))
                .wrapping_add((i.wrapping_add(1u32)).wrapping_mul(0xa0)),
        );
        i = i.wrapping_add(1u32);
    }
    m.w_u32(
        ((this.wrapping_add(off!(classVRAM, mTex_trans_wk))).wrapping_add(i.wrapping_mul(0xa0)))
            .wrapping_add(off!(_TEX_TRANS_WK, pNext)),
        0x0u32,
    );
    m.w_u32(
        this.wrapping_add(off!(classVRAM, mpTex_trans_wk_top)),
        this.wrapping_add(off!(classVRAM, mTex_trans_wk)),
    );
    m.leave(fp);
}

pub(super) fn run_1300f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_1300f0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::FRAME_INFO, Be_flg) == 0x0);
    assert!(core::mem::offset_of!(sor_types::TEX_INFO, Attribute) == 0x10);
    assert!(core::mem::offset_of!(sor_types::_TEX_INFO_HEAD, Attribute) == 0x4);
    assert!(core::mem::offset_of!(sor_types::_TEX_TRANS_WK, pNext) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classVRAM, mFrame_info_buf) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classVRAM, mTex_info_buf) == 0x1088);
    assert!(core::mem::offset_of!(sor_types::classVRAM, mTex_info_head_buf) == 0x488);
    assert!(core::mem::offset_of!(sor_types::classVRAM, mTex_trans_wk) == 0x1c90);
    assert!(core::mem::offset_of!(sor_types::classVRAM, mpTex_trans_wk_top) == 0x3a90);
};
