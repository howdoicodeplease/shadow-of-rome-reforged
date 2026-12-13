//! Draft translations of `c_resource` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classRESOURCE::set_vram` at `0x13b120` (588 bytes), from `c_resource/13b120_set_vram.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_vram_13b120(g: &mut dyn Guest, this: u32, pSrc: u32, res_type: u8, kind: u32) -> u32 {
    let mut m = Mem::new(g);
    set_vram_13b120_body(&mut m, this, pSrc, res_type, kind)
}

fn set_vram_13b120_body(
    m: &mut Mem<'_>,
    this: u32,
    mut pSrc: u32,
    mut res_type: u8,
    mut kind: u32,
) -> u32 {
    let mut pHandle: u32 = 0u32;
    let mut pOh: u32 = 0u32;
    let mut pPh: u32 = 0u32;
    let mut ii: i32 = 0i32;
    let mut num: i32 = 0i32;
    if ((res_type as i32) == 1i32) {
        pOh = pSrc;
        pPh = pSrc.wrapping_add(0x10);
        num = (m.r_u8(pOh.wrapping_add(off!(OIM_HEADER, Pix_num))) as i32);
        ii = 0i32;
        'l0: loop {
            m.step();
            if !(ii < num) {
                break;
            }
            's1: {
                match (m.r_u8(pPh.wrapping_add(off!(PIX_HEADER, Depth))) as i32) {
                    27i32 | 44i32 | 36i32 => {}
                    19i32 => {
                        m.w_u8(pPh.wrapping_add(off!(PIX_HEADER, Depth)), 27u8);
                        {
                            let __t1 = pPh.wrapping_add(off!(PIX_HEADER, Size));
                            {
                                let __a = __t1;
                                let __v = (m.r_u32(__t1)).wrapping_shl(2u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                    20i32 => {
                        m.w_u8(pPh.wrapping_add(off!(PIX_HEADER, Depth)), 44u8);
                        {
                            let __t2 = pPh.wrapping_add(off!(PIX_HEADER, Size));
                            {
                                let __a = __t2;
                                let __v = (m.r_u32(__t2)).wrapping_shl(3u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                    _ => {}
                }
            }
            ii = ii.wrapping_add(1i32);
            pPh = pPh.wrapping_add(0x10);
        }
    }
    's0: {
        match (kind & 255u32) {
            16u32 => 's1: {
                match (kind.wrapping_shr(8u32) & 255u32) {
                    1u32 | 2u32 | 5u32 | 6u32 => {
                        if (!((kind.wrapping_shr(16u32) & 255u32) != 0)
                            || ((kind.wrapping_shr(16u32) & 255u32)
                                == (m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mRegion)))
                                    as u32)))
                        {
                            kind = (kind & 0xff00ffffu32);
                        } else {
                            return 0x0u32;
                        }
                    }
                    9u32 | 10u32 => {
                        if (!((kind.wrapping_shr(16u32) & 255u32) != 0)
                            || ((kind.wrapping_shr(16u32) & 255u32)
                                == (set_vram_13b120__lang_get(m) as u32)))
                        {
                            kind = (kind & 0xff00ffffu32);
                        } else {
                            return 0x0u32;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    pHandle = {
        let __t3: u32 = 0x4ecd50u32;
        let __t4: u32 = pSrc;
        let __t5: u8 = res_type;
        let __t6: u32 = kind;
        let __t7: u32 = 0u32;
        (m.call(
            0x12f1d0,
            &[
                rt::sx(__t3),
                rt::sx(__t4),
                __t5 as u64,
                rt::sx(__t6),
                rt::sx(__t7),
            ],
            &[],
        )
        .0 as u32)
    };
    's0: {
        match (kind & 255u32) {
            16u32 => 's1: {
                match (kind.wrapping_shr(8u32) & 255u32) {
                    0u32 => {
                        {
                            let __t8: u32 = 0x4c3520u32;
                            let __t9: u32 = pHandle;
                            {
                                let _ = m.call(0x13d040, &[rt::sx(__t8), rt::sx(__t9)], &[]);
                            }
                        };
                    }
                    _ => {}
                }
            }
            18u32 => {}
            _ => {}
        }
    }
    return pHandle;
}

fn set_vram_13b120__lang_get(m: &mut Mem<'_>) -> u8 {
    let mut lang: i32 = 0i32;
    if !(m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mMess_type))) != 0) {
        lang = (if ((m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mLanguage))) as i32)
            == 2i32)
        {
            1i32
        } else {
            (m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mLanguage))) as i32)
        });
    } else {
        lang = 2i32;
    }
    return (lang as u8);
}

pub(super) fn run_13b120(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(set_vram_13b120_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u8,
            rt_arg(int, 3) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::OIM_HEADER, Pix_num) == 0xb);
    assert!(core::mem::offset_of!(sor_types::PIX_HEADER, Depth) == 0xa);
    assert!(core::mem::offset_of!(sor_types::PIX_HEADER, Size) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mLanguage) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mMess_type) == 0xf);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mRegion) == 0x1);
};

/// `classRESOURCE::resource_set` at `0x13b370` (1536 bytes), from `c_resource/13b370_resource_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn resource_set_13b370(g: &mut dyn Guest, this: u32, file_id: i32, res_id: u8, pFn: u32) {
    let mut m = Mem::new(g);
    resource_set_13b370_body(&mut m, this, file_id, res_id, pFn)
}

fn resource_set_13b370_body(
    m: &mut Mem<'_>,
    this: u32,
    mut file_id: i32,
    mut res_id: u8,
    mut pFn: u32,
) {
    let fp = m.enter(8);
    let mut heap_adr: u32 = 0u32;
    let mut load_remain_size: u32 = 0u32;
    let mut size: u32 = 0u32;
    let mut file_remain_size: i32 = 0i32;
    let mut sect_idx: u32 = 0u32;
    let mut heap_info: u32 = 0u32;
    let mut hdtmp: u32 = 0u32;
    let mut pBuf: u32 = 0u32;
    let mut pStack: u32 = 0u32;
    let mut pFile_info: u32 = 0u32;
    let mut result: u32 = 0u32;
    let mut decode_size: u32 = 0u32;
    let mut cpk_head_size: u32 = 0u32;
    let mut cpk_size: u32 = 0u32;
    let mut i: i32 = 0i32;
    sect_idx = 0u32;
    heap_adr = {
        hdtmp = {
            let __t1: u32 = 0x4bd6c0u32;
            let __t2: u32 = 0x40000u32;
            let __t3: i32 = 64i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        let __t4: u32 = hdtmp;
        __t4
    };
    if ((({
        pStack = {
            let __t5: u32 = 0x551140u32;
            let __t6: i32 = file_id;
            (m.call(0x2f0830, &[rt::sx(__t5), __t6 as i64 as u64], &[]).0 as u32)
        };
        let __t7: u32 = pStack;
        __t7
    } as u32)
        != 0u32)
        && (({
            let __t8: u32 = 0x551140u32;
            let __t9: i32 = file_id;
            (m.call(0x2f0790, &[rt::sx(__t8), __t9 as i64 as u64], &[]).0 as i8)
        } as i32)
            == 0i32))
    {
        let _ = {
            let __t10: u32 = 0x551140u32;
            let __t11: i32 = file_id;
            (m.call(0x2f0730, &[rt::sx(__t10), __t11 as i64 as u64], &[])
                .0 as i8)
        };
        {
            let __t12: i32 = file_id;
            let __t13: u32 = pStack;
            let __t14: u32 = 0u32;
            let __t17: u32 = ({
                let __t15: u32 = 0x551140u32;
                let __t16: i32 = file_id;
                (m.call(0x2f07e0, &[rt::sx(__t15), __t16 as i64 as u64], &[])
                    .0 as u32)
            })
            .wrapping_shr(11u32);
            let __t18: u32 = pFn;
            let __t19: u8 = 1u8;
            {
                let _ = m.call(
                    0x281c30,
                    &[
                        __t12 as i64 as u64,
                        rt::sx(__t13),
                        rt::sx(__t14),
                        rt::sx(__t17),
                        rt::sx(__t18),
                        __t19 as u64,
                    ],
                    &[],
                );
            }
        };
    }
    if ((pStack as u32) != 0u32) {
        let _ = {
            let __t20: u32 = heap_adr;
            let __t21: u32 = pStack;
            let __t22: u32 = 0x40000u32;
            (m.call(
                0x125ba0,
                &[rt::sx(__t20), rt::sx(__t21), rt::sx(__t22)],
                &[],
            )
            .0 as u32)
        };
        pStack = pStack.wrapping_add(0x40000);
    } else {
        {
            let __t23: i32 = file_id;
            let __t24: u32 = heap_adr;
            let __t25: u32 = 0u32;
            let __t26: u32 = 128u32;
            let __t27: u32 = pFn;
            let __t28: u8 = 1u8;
            {
                let _ = m.call(
                    0x281c30,
                    &[
                        __t23 as i64 as u64,
                        rt::sx(__t24),
                        rt::sx(__t25),
                        rt::sx(__t26),
                        rt::sx(__t27),
                        __t28 as u64,
                    ],
                    &[],
                );
            }
        };
    }
    let _ = {
        let __t29: u32 = (fp + 0);
        let __t30: u32 = hdtmp;
        let __t31: u32 = 8u32;
        (m.call(
            0x125ba0,
            &[rt::sx(__t29), rt::sx(__t30), rt::sx(__t31)],
            &[],
        )
        .0 as u32)
    };
    hdtmp = hdtmp.wrapping_add(8);
    pFile_info = {
        heap_info = {
            let __t32: u32 = 0x4bd6c0u32;
            let __t33: u32 = ((m.r_u8((fp + 0).wrapping_add(off!(FILE_LINK_HEADER, File_num)))
                as i32)
                .wrapping_mul(16i32) as u32);
            let __t34: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t32), rt::sx(__t33), __t34 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        let __t35: u32 = heap_info;
        __t35
    };
    let _ = {
        let __t36: u32 = pFile_info;
        let __t37: u32 = hdtmp;
        let __t38: u32 = ((m.r_u8((fp + 0).wrapping_add(off!(FILE_LINK_HEADER, File_num))) as i32)
            .wrapping_mul(16i32) as u32);
        (m.call(
            0x125ba0,
            &[rt::sx(__t36), rt::sx(__t37), rt::sx(__t38)],
            &[],
        )
        .0 as u32)
    };
    hdtmp = hdtmp.wrapping_add(
        ((m.r_u8((fp + 0).wrapping_add(off!(FILE_LINK_HEADER, File_num))) as i32)
            .wrapping_mul(16i32) as u32),
    );
    load_remain_size = (0x3fff8i32.wrapping_sub(
        (m.r_u8((fp + 0).wrapping_add(off!(FILE_LINK_HEADER, File_num))) as i32)
            .wrapping_mul(16i32),
    ) as u32);
    load_remain_size = (load_remain_size & 0xfffffff0u32);
    hdtmp = (((hdtmp as u32).wrapping_add(15u32) & 0xfffffff0u32) as u32);
    if ((res_id as i32) == 0i32) {
        pBuf = m.r_u32(this.wrapping_add(0x10 /* classRESOURCE::mSys_adr */));
    } else {
        if ((res_id as i32) == 1i32) {
            pBuf = m.r_u32(this.wrapping_add(0x1c /* classRESOURCE::mArea_adr */));
        } else {
            pBuf = (m.r_u32(0x4ecd44u32) as u32);
        }
    }
    pBuf = (((pBuf as u32).wrapping_add(63u32) & 0xffffffc0u32) as u32);
    i = (m.r_u8((fp + 0).wrapping_add(off!(FILE_LINK_HEADER, File_num))) as i32);
    'l0: loop {
        m.step();
        if !(i > 0i32) {
            break;
        }
        pBuf = (((pBuf as u32).wrapping_add(63u32) & 0xffffffc0u32) as u32);
        result = {
            let __t39: u32 = hdtmp;
            (m.call(0x29ff40, &[rt::sx(__t39)], &[]).0 as u32)
        };
        if (result == 0u32) {
            let _ = {
                let __t40: u32 = hdtmp;
                (m.call(0x29ffa0, &[rt::sx(__t40)], &[]).0 as u32)
            };
            cpk_size = {
                let __t41: u32 = hdtmp;
                (m.call(0x29fc70, &[rt::sx(__t41)], &[]).0 as u32)
            };
            decode_size = 0u32;
            cpk_head_size = 16u32;
            hdtmp = hdtmp.wrapping_add(0x10);
        }
        file_remain_size = (m.r_u32(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size))) as i32);
        'l1: loop {
            m.step();
            'c1: {
                size = (if (load_remain_size < (file_remain_size as u32)) {
                    load_remain_size
                } else {
                    (file_remain_size as u32)
                });
                if (result == 0u32) {
                    decode_size = decode_size.wrapping_add({
                        let __t42: u32 = hdtmp;
                        let __t43: u32 = pBuf.wrapping_add(decode_size);
                        let __t44: u32 = size.wrapping_sub(cpk_head_size);
                        (m.call(
                            0x2a0030,
                            &[rt::sx(__t42), rt::sx(__t43), rt::sx(__t44)],
                            &[],
                        )
                        .0 as u32)
                    });
                    let _ = {
                        let __t45: u32 = 0x551140u32;
                        let __t46: u32 = pBuf.wrapping_add(decode_size);
                        (m.call(0x2f0880, &[rt::sx(__t45), rt::sx(__t46)], &[]).0 as i32)
                    };
                } else {
                    let _ = {
                        let __t47: u32 = (pBuf.wrapping_add(
                            m.r_u32(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size))),
                        ))
                        .wrapping_sub((file_remain_size as u32));
                        let __t48: u32 = hdtmp;
                        let __t49: u32 = size;
                        (m.call(
                            0x125ba0,
                            &[rt::sx(__t47), rt::sx(__t48), rt::sx(__t49)],
                            &[],
                        )
                        .0 as u32)
                    };
                    let _ = {
                        let __t50: u32 = 0x551140u32;
                        let __t51: u32 = ((pBuf.wrapping_add(
                            m.r_u32(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size))),
                        ))
                        .wrapping_sub((file_remain_size as u32)))
                        .wrapping_add(size);
                        (m.call(0x2f0880, &[rt::sx(__t50), rt::sx(__t51)], &[]).0 as i32)
                    };
                }
                load_remain_size = load_remain_size.wrapping_sub(size);
                file_remain_size = ((file_remain_size as u32).wrapping_sub(size) as i32);
                if (load_remain_size == 0u32) {
                    sect_idx = sect_idx.wrapping_add(128u32);
                    size = 0u32;
                    hdtmp = heap_adr;
                    load_remain_size = 0x40000u32;
                    if ((pStack as u32) != 0u32) {
                        let _ = {
                            let __t52: u32 = hdtmp;
                            let __t53: u32 = pStack;
                            let __t54: u32 = load_remain_size;
                            (m.call(
                                0x125ba0,
                                &[rt::sx(__t52), rt::sx(__t53), rt::sx(__t54)],
                                &[],
                            )
                            .0 as u32)
                        };
                        pStack = pStack.wrapping_add(load_remain_size);
                    } else {
                        {
                            let __t55: i32 = file_id;
                            let __t56: u32 = hdtmp;
                            let __t57: u32 = sect_idx;
                            let __t58: u32 = 128u32;
                            let __t59: u32 = pFn;
                            let __t60: u8 = 1u8;
                            {
                                let _ = m.call(
                                    0x281c30,
                                    &[
                                        __t55 as i64 as u64,
                                        rt::sx(__t56),
                                        rt::sx(__t57),
                                        rt::sx(__t58),
                                        rt::sx(__t59),
                                        __t60 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    cpk_head_size = 0u32;
                }
            }
            if !(file_remain_size > 0i32) {
                break;
            }
        }
        hdtmp = hdtmp.wrapping_add((size.wrapping_add(15u32) & 0xfffffff0u32));
        if (result == 0u32) {
            let _ = (m.call(0x2a0130, &[], &[]).0 as u32);
            m.w_u32(
                pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size)),
                cpk_size,
            );
            hdtmp = hdtmp.wrapping_sub(cpk_head_size);
        }
        if ((res_id as i32) == 0i32) {
            m.w_u32(this.wrapping_add(0x10 /* classRESOURCE::mSys_adr */), pBuf);
        }
        if ((res_id as i32) == 1i32) {
            m.w_u32(this.wrapping_add(0x1c /* classRESOURCE::mArea_adr */), pBuf);
        }
        pBuf = {
            let __t61: u32 = this;
            let __t62: u32 = pBuf;
            let __t63: u32 = pFile_info;
            (m.call(
                0x138ca0,
                &[rt::sx(__t61), rt::sx(__t62), rt::sx(__t63)],
                &[],
            )
            .0 as u32)
        };
        if (((res_id as i32) == 0i32)
            && ((m.r_u32(this.wrapping_add(0x10 /* classRESOURCE::mSys_adr */)) as u32)
                != (pBuf as u32)))
        {
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Link_type));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Link_type)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Group));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Group)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Id));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Id)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Type));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Type)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Ofs));
                let __v = ((pBuf
                    .wrapping_sub(m.r_u32(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size)))))
                .wrapping_sub(0xd40000) as u32);
                m.w_u32(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Size));
                let __v = m.r_u32(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size)));
                m.w_u32(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(0xc /* FILE_LINK_INFO::Custom32 */);
                let __v = m.r_u32(pFile_info.wrapping_add(0xc /* FILE_LINK_INFO::Custom32 */));
                m.w_u32(__a, __v);
            }
            {
                let __t64 = this.wrapping_add(0xe /* classRESOURCE::mSys_num */);
                {
                    let __a = __t64;
                    let __v = ((m.r_u16(__t64) as i32).wrapping_add(1i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
        }
        if (((res_id as i32) == 1i32)
            && ((m.r_u32(this.wrapping_add(0x1c /* classRESOURCE::mArea_adr */)) as u32)
                != (pBuf as u32)))
        {
            {
                let __a = ((m.r_u32(this.wrapping_add(0x20 /* classRESOURCE::mArea_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0x1a /* classRESOURCE::mArea_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Link_type));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Link_type)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x20 /* classRESOURCE::mArea_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0x1a /* classRESOURCE::mArea_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Group));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Group)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x20 /* classRESOURCE::mArea_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0x1a /* classRESOURCE::mArea_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Id));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Id)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x20 /* classRESOURCE::mArea_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0x1a /* classRESOURCE::mArea_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Type));
                let __v = m.r_u8(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Type)));
                m.w_u8(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x20 /* classRESOURCE::mArea_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0x1a /* classRESOURCE::mArea_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Ofs));
                let __v = ((pBuf
                    .wrapping_sub(m.r_u32(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size)))))
                .wrapping_sub(0xdb0000) as u32);
                m.w_u32(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x20 /* classRESOURCE::mArea_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0x1a /* classRESOURCE::mArea_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(off!(FILE_LINK_INFO, Size));
                let __v = m.r_u32(pFile_info.wrapping_add(off!(FILE_LINK_INFO, Size)));
                m.w_u32(__a, __v);
            }
            {
                let __a = ((m.r_u32(this.wrapping_add(0x14 /* classRESOURCE::mSys_info */)))
                    .wrapping_add(
                        (m.r_u16(this.wrapping_add(0xe /* classRESOURCE::mSys_num */)) as u32)
                            .wrapping_mul(0x10),
                    ))
                .wrapping_add(0xc /* FILE_LINK_INFO::Custom32 */);
                let __v = m.r_u32(pFile_info.wrapping_add(0xc /* FILE_LINK_INFO::Custom32 */));
                m.w_u32(__a, __v);
            }
            {
                let __t65 = this.wrapping_add(0x1a /* classRESOURCE::mArea_num */);
                {
                    let __a = __t65;
                    let __v = ((m.r_u16(__t65) as i32).wrapping_add(1i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
        }
        i = i.wrapping_sub(1i32);
        pFile_info = pFile_info.wrapping_add(0x10);
    }
    {
        let __t66: u32 = 0x4bd6c0u32;
        let __t67: u32 = heap_adr;
        {
            let _ = m.call(0x12c5c0, &[rt::sx(__t66), rt::sx(__t67)], &[]);
        }
    };
    {
        let __t68: u32 = 0x4bd6c0u32;
        let __t69: u32 = heap_info;
        {
            let _ = m.call(0x12c5c0, &[rt::sx(__t68), rt::sx(__t69)], &[]);
        }
    };
    if ((res_id as i32) == 2i32) {
        m.w_u32(0x4ecd44u32, (pBuf as u32));
        let _ = {
            let __t70: u32 = 0x551140u32;
            let __t71: u32 = (m.r_u32(0x4ecd44u32) as u32);
            (m.call(0x2f0880, &[rt::sx(__t70), rt::sx(__t71)], &[]).0 as i32)
        };
    }
    m.leave(fp);
}

pub(super) fn run_13b370(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        resource_set_13b370_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as u8,
            rt_arg(int, 3) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::FILE_LINK_HEADER, File_num) == 0x4);
    assert!(core::mem::offset_of!(sor_types::FILE_LINK_INFO, Group) == 0x1);
    assert!(core::mem::offset_of!(sor_types::FILE_LINK_INFO, Id) == 0x2);
    assert!(core::mem::offset_of!(sor_types::FILE_LINK_INFO, Link_type) == 0x0);
    assert!(core::mem::offset_of!(sor_types::FILE_LINK_INFO, Ofs) == 0x4);
    assert!(core::mem::offset_of!(sor_types::FILE_LINK_INFO, Size) == 0x8);
    assert!(core::mem::offset_of!(sor_types::FILE_LINK_INFO, Type) == 0x3);
};

/// `classRESOURCE::world_data_load` at `0x13b970` (132 bytes), from `c_resource/13b970_world_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn world_data_load_13b970(g: &mut dyn Guest, this: u32, area_no: u32) {
    let mut m = Mem::new(g);
    world_data_load_13b970_body(&mut m, this, area_no)
}

fn world_data_load_13b970_body(m: &mut Mem<'_>, this: u32, mut area_no: u32) {
    let mut val: i32 = 0i32;
    let mut i: i32 = 0i32;
    val = (-1i32);
    area_no = (area_no.wrapping_shr(4u32) & 255u32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(m.r_i32(
            0x4275d0u32.wrapping_add((i as u32).wrapping_mul(8)), /* WORLD_DATA::id */
        ) >= 0i32)
        {
            break;
        }
        if (((area_no as u16) as i32)
            == m.r_i32(
                0x4275d0u32.wrapping_add((i as u32).wrapping_mul(8)), /* WORLD_DATA::id */
            ))
        {
            val = m.r_i32(
                (0x4275d0u32.wrapping_add((i as u32).wrapping_mul(8)))
                    .wrapping_add(4 /* WORLD_DATA::value */),
            );
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    if (val >= 0i32) {
        {
            let __t1: u32 = this;
            let __t2: i32 = val;
            let __t3: u8 = 2u8;
            let __t4: u32 = 0x0u32;
            {
                let _ = m.call(
                    0x13b370,
                    &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
                    &[],
                );
            }
        };
    }
}

pub(super) fn run_13b970(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        world_data_load_13b970_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classRESOURCE::subscreen_data_load` at `0x13ba00` (292 bytes), from `c_resource/13ba00_subscreen_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn subscreen_data_load_13ba00(
    g: &mut dyn Guest,
    this: u32,
    pAdr: u32,
    id: u8,
    type_: u8,
) -> i32 {
    let mut m = Mem::new(g);
    subscreen_data_load_13ba00_body(&mut m, this, pAdr, id, type_)
}

fn subscreen_data_load_13ba00_body(
    m: &mut Mem<'_>,
    this: u32,
    mut pAdr: u32,
    mut id: u8,
    mut type_: u8,
) -> i32 {
    let mut ret: i32 = 0i32;
    ret = 1i32;
    if ((pAdr as u32) != 0u32) {
        's0: {
            match (id as i32) {
                11i32 | 12i32 | 13i32 | 16i32 | 17i32 => {
                    {
                        let __a = 0x4ea168u32;
                        let __v = (m.r_i32(0x4ea168u32) | 0x8000i32);
                        m.w_i32(__a, __v);
                    }
                    let _ = {
                        let __t1: u32 = 0x4ecd50u32;
                        let __t2: u32 = pAdr;
                        let __t3: u8 = 9u8;
                        let __t4: u32 = ((((type_ as i32).wrapping_shl(16u32))
                            .wrapping_add((id as i32).wrapping_shl(8u32)))
                        .wrapping_add(35i32) as u32);
                        let __t5: u32 = 1u32;
                        (m.call(
                            0x12f1d0,
                            &[
                                rt::sx(__t1),
                                rt::sx(__t2),
                                __t3 as u64,
                                rt::sx(__t4),
                                rt::sx(__t5),
                            ],
                            &[],
                        )
                        .0 as u32)
                    };
                }
                3i32 | 2i32 | 0i32 | 6i32 => {
                    {
                        let __a = 0x4ea168u32;
                        let __v = (m.r_i32(0x4ea168u32) | 0x10000i32);
                        m.w_i32(__a, __v);
                    }
                    let _ = {
                        let __t6: u32 = 0x4ecd50u32;
                        let __t7: u32 = pAdr;
                        let __t8: u8 = 8u8;
                        let __t9: u32 = ((((type_ as i32).wrapping_shl(16u32))
                            .wrapping_add((id as i32).wrapping_shl(8u32)))
                        .wrapping_add(35i32) as u32);
                        let __t10: u32 = 1u32;
                        (m.call(
                            0x12f1d0,
                            &[
                                rt::sx(__t6),
                                rt::sx(__t7),
                                __t8 as u64,
                                rt::sx(__t9),
                                rt::sx(__t10),
                            ],
                            &[],
                        )
                        .0 as u32)
                    };
                }
                _ => {}
            }
        }
    } else {
        ret = 0i32;
    }
    return ret;
}

pub(super) fn run_13ba00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(subscreen_data_load_13ba00_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u8,
            rt_arg(int, 3) as u8,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `classRESOURCE::etc_data_load` at `0x13bb30` (132 bytes), from `c_resource/13bb30_etc_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn etc_data_load_13bb30(g: &mut dyn Guest, this: u32, a: u32, b: u32) {
    let mut m = Mem::new(g);
    etc_data_load_13bb30_body(&mut m, this, a, b)
}

fn etc_data_load_13bb30_body(m: &mut Mem<'_>, this: u32, mut a: u32, mut b: u32) {
    let mut sel_file_id: i32 = 0i32;
    let mut tbl: u32 = 0u32;
    sel_file_id = (-1i32);
    tbl = (m.call(0x1e6500, &[], &[]).0 as u32);
    if ((tbl as u32) != 0u32) {
        sel_file_id = (m.r_i16(tbl.wrapping_add(0xa)) as i32);
    }
    if (sel_file_id < 0i32) {
        return;
    }
    {
        let __t1: u32 = this;
        let __t2: i32 = sel_file_id;
        let __t3: u8 = 2u8;
        let __t4: u32 = 0x0u32;
        {
            let _ = m.call(
                0x13b370,
                &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
                &[],
            );
        }
    };
    if ((m.r_u8(0x551402u32) as i32) == 2i32) {
        if ((m.r_u16(0x507ecau32) as i32) != 0i32) {
            {
                let __t5: u32 = this;
                let __t6: i32 = 0x255i32;
                let __t7: u8 = 2u8;
                let __t8: u32 = 0x0u32;
                {
                    let _ = m.call(
                        0x13b370,
                        &[rt::sx(__t5), __t6 as i64 as u64, __t7 as u64, rt::sx(__t8)],
                        &[],
                    );
                }
            };
        }
    }
}

pub(super) fn run_13bb30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        etc_data_load_13bb30_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classRESOURCE::area_data_load` at `0x13bbc0` (356 bytes), from `c_resource/13bbc0_area_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area_data_load_13bbc0(g: &mut dyn Guest, this: u32, area_no: u32) {
    let mut m = Mem::new(g);
    area_data_load_13bbc0_body(&mut m, this, area_no)
}

fn area_data_load_13bbc0_body(m: &mut Mem<'_>, this: u32, mut area_no: u32) {
    let mut sel_file_id: i32 = 0i32;
    let mut i: i32 = 0i32;
    sel_file_id = (-1i32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(m.r_i32(
            0x4603b0u32.wrapping_add((i as u32).wrapping_mul(8)), /* AREA_FILE_TBL::no */
        ) >= 0i32)
        {
            break;
        }
        if (((area_no as u16) as i32)
            == m.r_i32(
                0x4603b0u32.wrapping_add((i as u32).wrapping_mul(8)), /* AREA_FILE_TBL::no */
            ))
        {
            sel_file_id = m.r_i32(
                (0x4603b0u32.wrapping_add((i as u32).wrapping_mul(8)))
                    .wrapping_add(4 /* AREA_FILE_TBL::file_id */),
            );
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    if (sel_file_id < 0i32) {
        sel_file_id = 0x17ci32;
    }
    {
        let __t1: u32 = 0x551140u32;
        let __t2: u32 = m.r_u32(0x4ecd44u32);
        let __t3: u32 = (sel_file_id as u32);
        let __t4: u16 = 0u16;
        let __t5: u16 = 1u16;
        {
            let _ = m.call(
                0x2f05d0,
                &[
                    rt::sx(__t1),
                    rt::sx(__t2),
                    rt::sx(__t3),
                    __t4 as u64,
                    __t5 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t6: u32 = this;
        let __t7: i32 = sel_file_id;
        let __t8: u8 = 2u8;
        let __t9: u32 = 0x0u32;
        {
            let _ = m.call(
                0x13b370,
                &[rt::sx(__t6), __t7 as i64 as u64, __t8 as u64, rt::sx(__t9)],
                &[],
            );
        }
    };
    if (((m.r_u8(0x551402u32) as i32) == 2i32) && ((m.r_u16(0x507ecau32) as i32) != 0i32)) {
        {
            let __t10: u32 = this;
            let __t11: i32 = 0x255i32;
            let __t12: u8 = 2u8;
            let __t13: u32 = 0x0u32;
            {
                let _ = m.call(
                    0x13b370,
                    &[
                        rt::sx(__t10),
                        __t11 as i64 as u64,
                        __t12 as u64,
                        rt::sx(__t13),
                    ],
                    &[],
                );
            }
        };
    }
    {
        let __t14: u32 = this;
        let __t15: i32 = (m.r_u16(0x4be2e8u32) as i32);
        area_data_load_13bbc0__prog_set(m, __t14, __t15)
    };
}

fn area_data_load_13bbc0__prog_set(m: &mut Mem<'_>, mut pRes: u32, mut no: i32) {
    let mut i: i32 = 0i32;
    i = 0i32;
    if ((m.r_u32(pRes.wrapping_add(off!(classRESOURCE, mpArea_prog))) as u32) == 0u32) {
        'l0: loop {
            m.step();
            if !((m.r_i16(
                0x427660u32.wrapping_add((i as u32).wrapping_mul(8)), /* AREA_PROG_TBL::no */
            ) as i32)
                >= 0i32)
            {
                break;
            }
            if (no
                == (m.r_i16(
                    0x427660u32.wrapping_add((i as u32).wrapping_mul(8)), /* AREA_PROG_TBL::no */
                ) as i32))
            {
                if ((m.r_i16(
                    (0x427660u32.wrapping_add((i as u32).wrapping_mul(8)))
                        .wrapping_add(2 /* AREA_PROG_TBL::sub */),
                ) as i32)
                    < 0i32)
                {
                    {
                        let __a = pRes.wrapping_add(off!(classRESOURCE, mpArea_prog));
                        let __v = m.r_u32(
                            (0x427660u32.wrapping_add((i as u32).wrapping_mul(8)))
                                .wrapping_add(4 /* AREA_PROG_TBL::func */),
                        );
                        m.w_u32(__a, __v);
                    }
                }
                break 'l0;
            }
            i = i.wrapping_add(1i32);
        }
    }
}

pub(super) fn run_13bbc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area_data_load_13bbc0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpArea_prog) == 0x8);
};

/// `classRESOURCE::player_data_load` at `0x13bdc0` (624 bytes), from `c_resource/13bdc0_player_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn player_data_load_13bdc0(g: &mut dyn Guest, this: u32, id: u8, type_: u8) {
    let mut m = Mem::new(g);
    player_data_load_13bdc0_body(&mut m, this, id, type_)
}

fn player_data_load_13bdc0_body(m: &mut Mem<'_>, this: u32, mut id: u8, mut type_: u8) {
    let mut pInfo: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut file: i32 = 0i32;
    file = {
        let __t1: u8 = id;
        let __t2: u8 = type_;
        player_data_load_13bdc0__pl_file_get(m, __t1, __t2)
    };
    if (((m.r_i16(this.wrapping_add(off!(classRESOURCE, mPl_resource))) as i32) >= 0i32)
        && ((m.r_i16(this.wrapping_add(off!(classRESOURCE, mPl_resource))) as i32) == file))
    {
        pInfo = 0xd40000u32;
        i = 0u32;
        'l0: loop {
            m.step();
            if !(i < (m.r_u16(this.wrapping_add(off!(classRESOURCE, mPl_resource_cnt))) as u32)) {
                break;
            }
            let _ = {
                let __t3: u32 = this;
                let __t4: u32 = ((m.r_u32(pInfo.wrapping_add(4 /* FILE_LINK_INFO::mOfs */)))
                    .wrapping_add(0xd40000u32) as u32);
                let __t5: u32 = pInfo;
                (m.call(0x138ca0, &[rt::sx(__t3), rt::sx(__t4), rt::sx(__t5)], &[])
                    .0 as u32)
            };
            i = i.wrapping_add(1u32);
            pInfo = pInfo.wrapping_add(0x10);
        }
    } else {
        if (m.r_u32(this.wrapping_add(off!(classRESOURCE, mpPl_modle_data))) != 0) {
            m.w_u32(
                this.wrapping_add(off!(classRESOURCE, mpPl_modle_data)),
                0x0u32,
            );
        }
        {
            let __t6: u32 = 0x4ecd50u32;
            let __t7: u8 = 2u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t6), __t7 as u64], &[]);
            }
        };
        {
            let __t8: u32 = 0x4ecd50u32;
            let __t9: u8 = 2u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t8), __t9 as u64], &[]);
            }
        };
        {
            let __t10: u32 = this;
            let __t11: i32 = 2i32;
            player_data_load_13bdc0__resource_res_man_clear(m, __t10, __t11)
        };
        {
            let __t12: u32 = this;
            let __t13: i32 = 3i32;
            player_data_load_13bdc0__resource_res_man_clear(m, __t12, __t13)
        };
        m.w_i16(
            this.wrapping_add(off!(classRESOURCE, mPl_resource)),
            (-1i16),
        );
        m.w_u16(
            this.wrapping_add(off!(classRESOURCE, mPl_resource_cnt)),
            0u16,
        );
        m.w_i16(
            this.wrapping_add(off!(classRESOURCE, mPl_resource_ex)),
            (-1i16),
        );
        m.w_u16(
            this.wrapping_add(off!(classRESOURCE, mPl_resource_cnt_ex)),
            0u16,
        );
        m.w_i16(
            this.wrapping_add(off!(classRESOURCE, mPl_resource)),
            (file as i16),
        );
        m.w_u16(
            this.wrapping_add(off!(classRESOURCE, mPl_resource_cnt)),
            0u16,
        );
        m.w_u32(
            this.wrapping_add(off!(classRESOURCE, mpPl_resource_data)),
            0xd40200u32,
        );
        m.w_u32(
            this.wrapping_add(off!(classRESOURCE, mpPl_resource_info)),
            0xd40000u32,
        );
        {
            let __t14: u32 = this;
            let __t15: i32 = file;
            let __t16: u8 = 0u8;
            let __t17: u32 = 0x0u32;
            {
                let _ = m.call(
                    0x13b370,
                    &[
                        rt::sx(__t14),
                        __t15 as i64 as u64,
                        __t16 as u64,
                        rt::sx(__t17),
                    ],
                    &[],
                );
            }
        };
    }
    if ((player_data_load_13bdc0__pl_item_lv(m) as i32) != 1i32) {
        m.w_i16(
            this.wrapping_add(off!(classRESOURCE, mPl_resource_ex)),
            (-1i16),
        );
    } else {
        if ((m.r_i16(this.wrapping_add(off!(classRESOURCE, mPl_resource_ex))) as i32) >= 0i32) {
            pInfo = 0xdb0000u32;
            i = 0u32;
            'l0: loop {
                m.step();
                if !(i
                    < (m.r_u16(this.wrapping_add(off!(classRESOURCE, mPl_resource_cnt_ex))) as u32))
                {
                    break;
                }
                let _ = {
                    let __t18: u32 = this;
                    let __t19: u32 = ((m.r_u32(pInfo.wrapping_add(4 /* FILE_LINK_INFO::mOfs */)))
                        .wrapping_add(0xdb0000u32) as u32);
                    let __t20: u32 = pInfo;
                    (m.call(
                        0x138ca0,
                        &[rt::sx(__t18), rt::sx(__t19), rt::sx(__t20)],
                        &[],
                    )
                    .0 as u32)
                };
                i = i.wrapping_add(1u32);
                pInfo = pInfo.wrapping_add(0x10);
            }
        } else {
            m.w_i16(
                this.wrapping_add(off!(classRESOURCE, mPl_resource_ex)),
                1i16,
            );
            m.w_u16(
                this.wrapping_add(off!(classRESOURCE, mPl_resource_cnt_ex)),
                0u16,
            );
            m.w_u32(
                this.wrapping_add(off!(classRESOURCE, mpPl_resource_data_ex)),
                0xdb0200u32,
            );
            m.w_u32(
                this.wrapping_add(off!(classRESOURCE, mpPl_resource_info_ex)),
                0xdb0000u32,
            );
            {
                let __t21: u32 = this;
                let __t22: i32 = 0x201i32;
                let __t23: u8 = 1u8;
                let __t24: u32 = 0x0u32;
                {
                    let _ = m.call(
                        0x13b370,
                        &[
                            rt::sx(__t21),
                            __t22 as i64 as u64,
                            __t23 as u64,
                            rt::sx(__t24),
                        ],
                        &[],
                    );
                }
            };
        }
    }
}

fn player_data_load_13bdc0__resource_res_man_clear(m: &mut Mem<'_>, this: u32, mut no: i32) {
    let _ = {
        let __t1: u32 = (this.wrapping_add(off!(classRESOURCE, res_man_tbl)))
            .wrapping_add((no as u32).wrapping_mul(0x400));
        let __t2: i32 = 0i32;
        let __t3: u32 = 0x400u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    m.w_u32(
        (this.wrapping_add(off!(classRESOURCE, res_man_num)))
            .wrapping_add((no as u32).wrapping_mul(4)),
        0u32,
    );
}

fn player_data_load_13bdc0__pl_item_lv(m: &mut Mem<'_>) -> u8 {
    return ((if player_data_load_13bdc0__pl_kind_is_main(m) {
        0i32
    } else {
        (if (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
            1i32
        } else {
            2i32
        })
    }) as u8);
}

fn player_data_load_13bdc0__pl_kind_is_main(m: &mut Mem<'_>) -> bool {
    return ((((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 0i32)
        || (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

fn player_data_load_13bdc0__pl_file_get(m: &mut Mem<'_>, mut id: u8, mut type_: u8) -> i32 {
    let mut i: i32 = 0i32;
    let mut file: i32 = 0i32;
    let mut key: u32 = 0u32;
    file = (-1i32);
    key = (((id as i32).wrapping_shl(8u32) | (type_ as i32)) as u32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(m.r_i32(
            0x427520u32.wrapping_add((i as u32).wrapping_mul(8)), /* PL_FILE_TBL::key */
        ) >= 0i32)
        {
            break;
        }
        if (key
            == (m.r_i32(
                0x427520u32.wrapping_add((i as u32).wrapping_mul(8)), /* PL_FILE_TBL::key */
            ) as u32))
        {
            file = m.r_i32(
                (0x427520u32.wrapping_add((i as u32).wrapping_mul(8)))
                    .wrapping_add(4 /* PL_FILE_TBL::file */),
            );
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    return file;
}

pub(super) fn run_13bdc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        player_data_load_13bdc0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
            rt_arg(int, 2) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mPl_resource) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mPl_resource_cnt) == 0xe);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mPl_resource_cnt_ex) == 0x1a);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mPl_resource_ex) == 0x18);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpPl_modle_data) == 0x31c);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpPl_resource_data) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpPl_resource_data_ex) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpPl_resource_info) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpPl_resource_info_ex) == 0x20);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, res_man_num) == 0x3b20);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, res_man_tbl) == 0x320);
};

/// `classRESOURCE::demo_data_load` at `0x13c030` (1356 bytes), from `c_resource/13c030_demo_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn demo_data_load_13c030(g: &mut dyn Guest, this: u32, demo_type: u8, demo_kind: u8) {
    let mut m = Mem::new(g);
    demo_data_load_13c030_body(&mut m, this, demo_type, demo_kind)
}

fn demo_data_load_13c030_body(m: &mut Mem<'_>, this: u32, mut demo_type: u8, mut demo_kind: u8) {
    let mut file_id: i32 = 0i32;
    file_id = (-1i32);
    's0: {
        match (demo_type as i32) {
            0i32 => {
                file_id = m.r_i32(0x427af0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
            }
            1i32 => {
                file_id = m.r_i32(0x427b10u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
            }
            2i32 => {
                file_id = m.r_i32(0x427b40u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
            }
            3i32 => {
                file_id = m.r_i32(0x427ba0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
            }
            4i32 => {
                file_id = m.r_i32(0x427c30u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
            }
            5i32 => {
                file_id = 0x122i32;
            }
            6i32 => 's1: {
                match (demo_kind as i32) {
                    0i32 => {
                        file_id = 0x25bi32;
                    }
                    1i32 => {
                        file_id = 0x262i32;
                    }
                    2i32 => 's2: {
                        match ((demo_data_load_13c030__lang_get(m) as u8) as i32) {
                            2i32 => {
                                file_id = 0x25ci32;
                            }
                            1i32 => {
                                file_id = 0x260i32;
                            }
                            4i32 => {
                                file_id = 0x25ei32;
                            }
                            5i32 => {
                                file_id = 0x25di32;
                            }
                            6i32 => {
                                file_id = 0x261i32;
                            }
                            7i32 => {
                                file_id = 0x25fi32;
                            }
                            8i32 => {
                                file_id = 0x260i32;
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            7i32 => {
                file_id = 120i32;
            }
            8i32 => {
                file_id = m.r_i32(0x427cc0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
            }
            9i32 => 's1: {
                match ((demo_data_load_13c030__lang_get(m) as u8) as i32) {
                    2i32 => {
                        file_id = 0x120i32;
                    }
                    1i32 => {
                        file_id = 0x120i32;
                    }
                    4i32 => {
                        file_id = 0x257i32;
                    }
                    5i32 => {
                        file_id = 0x256i32;
                    }
                    6i32 => {
                        file_id = 0x259i32;
                    }
                    7i32 => {
                        file_id = 0x258i32;
                    }
                    8i32 => {
                        file_id = 0x120i32;
                    }
                    _ => {}
                }
            }
            10i32 => {
                file_id = 0x10fi32;
            }
            11i32 => {
                file_id = 0x116i32;
            }
            12i32 => 's1: {
                match ((demo_data_load_13c030__lang_get(m) as u8) as i32) {
                    2i32 => {
                        file_id =
                            m.r_i32(0x427d90u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    1i32 => {
                        file_id =
                            m.r_i32(0x427d90u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    4i32 => {
                        file_id =
                            m.r_i32(0x427dd0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    5i32 => {
                        file_id =
                            m.r_i32(0x427db0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    6i32 => {
                        file_id =
                            m.r_i32(0x427e10u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    7i32 => {
                        file_id =
                            m.r_i32(0x427df0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    8i32 => {
                        file_id =
                            m.r_i32(0x427d90u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    _ => {}
                }
            }
            13i32 => 's1: {
                match ((demo_data_load_13c030__lang_get(m) as u8) as i32) {
                    2i32 => {
                        file_id =
                            m.r_i32(0x427e30u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    1i32 => {
                        file_id =
                            m.r_i32(0x427e30u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    4i32 => {
                        file_id =
                            m.r_i32(0x427fd0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    5i32 => {
                        file_id =
                            m.r_i32(0x427f00u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    6i32 => {
                        file_id =
                            m.r_i32(0x428170u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    7i32 => {
                        file_id =
                            m.r_i32(0x4280a0u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    8i32 => {
                        file_id =
                            m.r_i32(0x427e30u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
                    }
                    _ => {}
                }
            }
            14i32 => {
                file_id = 98i32;
            }
            15i32 => {
                file_id = m.r_i32(0x427d30u32.wrapping_add((demo_kind as u32).wrapping_mul(4)));
            }
            _ => {}
        }
    }
    if (file_id >= 0i32) {
        {
            let __t1: u32 = this;
            let __t2: i32 = file_id;
            let __t3: u8 = 2u8;
            let __t4: u32 = 0x0u32;
            {
                let _ = m.call(
                    0x13b370,
                    &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
                    &[],
                );
            }
        };
    }
}

fn demo_data_load_13c030__lang_get(m: &mut Mem<'_>) -> i32 {
    let mut lang: i32 = 0i32;
    if !(m.r_u8(0x55140fu32) != 0) {
        lang = (if ((m.r_u8(0x551404u32) as i32) == 2i32) {
            1i32
        } else {
            (m.r_u8(0x551404u32) as i32)
        });
        return lang;
    }
    return 2i32;
}

pub(super) fn run_13c030(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        demo_data_load_13c030_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
            rt_arg(int, 2) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classRESOURCE::title_data_load` at `0x13c580` (60 bytes), from `c_resource/13c580_title_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn title_data_load_13c580(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    title_data_load_13c580_body(&mut m, this)
}

fn title_data_load_13c580_body(m: &mut Mem<'_>, this: u32) {
    let mut v: u8 = 0u8;
    if ((m.r_u8(0x55140fu32) as i32) == 0i32) {
        v = m.r_u8(0x551404u32);
    } else {
        v = 0u8;
    }
    {
        let __t1: u32 = this;
        let __t2: i32 = m.r_i32(0x427d60u32.wrapping_add((v as u32).wrapping_mul(4)));
        let __t3: u8 = 2u8;
        let __t4: u32 = 0x0u32;
        {
            let _ = m.call(
                0x13b370,
                &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
                &[],
            );
        }
    };
}

pub(super) fn run_13c580(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        title_data_load_13c580_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classRESOURCE::palselect_data_load` at `0x13c5c0` (124 bytes), from `c_resource/13c5c0_palselect_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn palselect_data_load_13c5c0(g: &mut dyn Guest, this: u32, type_: i32) {
    let mut m = Mem::new(g);
    palselect_data_load_13c5c0_body(&mut m, this, type_)
}

fn palselect_data_load_13c5c0_body(m: &mut Mem<'_>, this: u32, mut type_: i32) {
    's0: {
        match type_ {
            0i32 => {
                {
                    let __t1: u32 = this;
                    let __t2: i32 = 0x128i32;
                    let __t3: u8 = 2u8;
                    let __t4: u32 = 0x0u32;
                    {
                        let _ = m.call(
                            0x13b370,
                            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
                            &[],
                        );
                    }
                };
            }
            2i32 => {
                {
                    let __t9: u32 = this;
                    let __t10: i32 = 0x23bi32;
                    let __t11: u8 = 2u8;
                    let __t12: u32 = 0x0u32;
                    {
                        let _ = m.call(
                            0x13b370,
                            &[
                                rt::sx(__t9),
                                __t10 as i64 as u64,
                                __t11 as u64,
                                rt::sx(__t12),
                            ],
                            &[],
                        );
                    }
                };
            }
            _ => {
                {
                    let __t5: u32 = this;
                    let __t6: i32 = 0x127i32;
                    let __t7: u8 = 2u8;
                    let __t8: u32 = 0x0u32;
                    {
                        let _ = m.call(
                            0x13b370,
                            &[rt::sx(__t5), __t6 as i64 as u64, __t7 as u64, rt::sx(__t8)],
                            &[],
                        );
                    }
                };
            }
        }
    }
}

pub(super) fn run_13c5c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        palselect_data_load_13c5c0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classRESOURCE::init_data_load` at `0x13c640` (252 bytes), from `c_resource/13c640_init_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_data_load_13c640(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    init_data_load_13c640_body(&mut m, this)
}

fn init_data_load_13c640_body(m: &mut Mem<'_>, this: u32) {
    let mut i: u32 = 0u32;
    let mut j: u32 = 0u32;
    let mut a1: u32 = 0u32;
    let mut a2: u8 = 0u8;
    m.w_i32(0x5510f4u32, 0i32);
    let _ = {
        let __t1: u32 = this;
        let __t2: i32 = 0x125i32;
        let __t3: u8 = 2u8;
        let __t4: u32 = 0x0u32;
        (m.call(
            0x13b370,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < (m.r_i32(this.wrapping_add(off!(classRESOURCE, mEffect_data_cnt))) as u32)) {
            break;
        }
        {
            let __t5: u32 = 0x4e7490u32;
            let __t6: u32 = m.r_u32(
                ((this.wrapping_add(off!(classRESOURCE, mEffect_data)))
                    .wrapping_add(i.wrapping_mul(0xc)))
                .wrapping_add(off!(RESOURCE_INFO, mpRes)),
            );
            let __t7: u8 = m.r_u8(
                ((this.wrapping_add(off!(classRESOURCE, mEffect_data)))
                    .wrapping_add(i.wrapping_mul(0xc)))
                .wrapping_add(off!(RESOURCE_INFO, mId)),
            );
            let __t8: u8 = m.r_u8(
                ((this.wrapping_add(off!(classRESOURCE, mEffect_data)))
                    .wrapping_add(i.wrapping_mul(0xc)))
                .wrapping_add(off!(RESOURCE_INFO, mType)),
            );
            let __t9: u32 = m.r_u32(
                ((this.wrapping_add(off!(classRESOURCE, mEffect_data)))
                    .wrapping_add(i.wrapping_mul(0xc)))
                .wrapping_add(off!(RESOURCE_INFO, mSize)),
            );
            {
                let _ = m.call(
                    0x1ec1d0,
                    &[
                        rt::sx(__t5),
                        rt::sx(__t6),
                        __t7 as u64,
                        __t8 as u64,
                        rt::sx(__t9),
                    ],
                    &[],
                );
            }
        };
        i = i.wrapping_add(1u32);
    }
    j = 0u32;
    'l0: loop {
        m.step();
        if !(j < (m.r_i32(this.wrapping_add(off!(classRESOURCE, mEfc_ovl_data_cnt))) as u32)) {
            break;
        }
        if ((m.r_i32(this.wrapping_add(off!(classRESOURCE, mEfc_ovl_data_cnt))) as u32) <= j) {
            a1 = 0u32;
        } else {
            a1 = (m.r_u32(
                (this.wrapping_add(off!(classRESOURCE, mpEfc_ovl_data)))
                    .wrapping_add(j.wrapping_mul(4)),
            ) as u32);
        }
        if ((m.r_i32(this.wrapping_add(off!(classRESOURCE, mEfc_ovl_data_cnt))) as u32) <= j) {
            a2 = 0u8;
        } else {
            a2 = m.r_u8((this.wrapping_add(off!(classRESOURCE, mpEfc_ovl_type))).wrapping_add(j));
        }
        {
            let __t10: u32 = 0x4e7490u32;
            let __t11: u32 = (a1 as u32);
            let __t12: u8 = a2;
            {
                let _ = m.call(0x1ebf40, &[rt::sx(__t10), rt::sx(__t11), __t12 as u64], &[]);
            }
        };
        j = j.wrapping_add(1u32);
    }
}

pub(super) fn run_13c640(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_data_load_13c640_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::RESOURCE_INFO, mId) == 0x2);
    assert!(core::mem::offset_of!(sor_types::RESOURCE_INFO, mSize) == 0x8);
    assert!(core::mem::offset_of!(sor_types::RESOURCE_INFO, mType) == 0x3);
    assert!(core::mem::offset_of!(sor_types::RESOURCE_INFO, mpRes) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mEfc_ovl_data_cnt) == 0x318);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mEffect_data) == 0x248);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mEffect_data_cnt) == 0x308);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpEfc_ovl_data) == 0x30c);
    assert!(core::mem::offset_of!(sor_types::classRESOURCE, mpEfc_ovl_type) == 0x314);
};
