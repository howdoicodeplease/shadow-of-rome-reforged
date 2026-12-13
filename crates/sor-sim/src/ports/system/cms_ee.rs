//! Draft translations of `cms_ee` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classCMS_EE::Cms_CreateCmsThread` at `0x27db20` (252 bytes), from `cms_ee/27db20_Cms_CreateCmsThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_createcmsthread_27db20(
    g: &mut dyn Guest,
    this: u32,
    func: u32,
    stack: u32,
    stack_size: u32,
) {
    let mut m = Mem::new(g);
    cms_createcmsthread_27db20_body(&mut m, this, func, stack, stack_size)
}

fn cms_createcmsthread_27db20_body(
    m: &mut Mem<'_>,
    this: u32,
    mut func: u32,
    mut stack: u32,
    mut stack_size: u32,
) {
    let mut id: i32 = 0i32;
    m.w_i32(
        (this.wrapping_add(0x720 /* classCMS_EE::mSema */)).wrapping_add(off!(SemaParam, maxCount)),
        1i32,
    );
    m.w_i32(
        (this.wrapping_add(0x720 /* classCMS_EE::mSema */))
            .wrapping_add(off!(SemaParam, initCount)),
        1i32,
    );
    'l0: while ({
        id = {
            let __t1: u32 = this.wrapping_add(0x720 /* classCMS_EE::mSema */);
            (m.call(0x10ece0, &[rt::sx(__t1)], &[]).0 as i32)
        };
        let __t2: i32 = id;
        __t2
    } < 0i32)
    {
        m.step();
    }
    m.w_i32(this.wrapping_add(0x758 /* classCMS_EE::mSema_id */), id);
    m.w_u32(
        (this.wrapping_add(0x6c0 /* classCMS_EE::mThread */))
            .wrapping_add(off!(ThreadParam, entry)),
        func,
    );
    m.w_u32(
        (this.wrapping_add(0x6c0 /* classCMS_EE::mThread */))
            .wrapping_add(off!(ThreadParam, stack)),
        stack,
    );
    m.w_i32(
        (this.wrapping_add(0x6c0 /* classCMS_EE::mThread */))
            .wrapping_add(off!(ThreadParam, stackSize)),
        (stack_size as i32),
    );
    m.w_i32(
        (this.wrapping_add(0x6c0 /* classCMS_EE::mThread */))
            .wrapping_add(off!(ThreadParam, initPriority)),
        32i32,
    );
    m.w_u32(
        (this.wrapping_add(0x6c0 /* classCMS_EE::mThread */))
            .wrapping_add(off!(ThreadParam, gpReg)),
        0x4b8a70u32,
    );
    'l0: while ({
        id = {
            let __t3: u32 = this.wrapping_add(0x6c0 /* classCMS_EE::mThread */);
            (m.call(0x10eae0, &[rt::sx(__t3)], &[]).0 as i32)
        };
        let __t4: i32 = id;
        __t4
    } < 0i32)
    {
        m.step();
    }
    m.w_i32(this.wrapping_add(0x750 /* classCMS_EE::mThread_id */), id);
    'l0: while ({
        id = {
            let __t5: i32 = m.r_i32(this.wrapping_add(0x750 /* classCMS_EE::mThread_id */));
            let __t6: u32 = 0x0u32;
            (m.call(0x10fe20, &[__t5 as i64 as u64, rt::sx(__t6)], &[]).0 as i32)
        };
        let __t7: i32 = id;
        __t7
    } < 0i32)
    {
        m.step();
    }
    m.w_i32(
        (this.wrapping_add(0x738 /* classCMS_EE::mCmd_sema */))
            .wrapping_add(off!(SemaParam, maxCount)),
        1i32,
    );
    m.w_i32(
        (this.wrapping_add(0x738 /* classCMS_EE::mCmd_sema */))
            .wrapping_add(off!(SemaParam, initCount)),
        1i32,
    );
    'l0: while ({
        id = {
            let __t8: u32 = this.wrapping_add(0x738 /* classCMS_EE::mCmd_sema */);
            (m.call(0x10ece0, &[rt::sx(__t8)], &[]).0 as i32)
        };
        let __t9: i32 = id;
        __t9
    } < 0i32)
    {
        m.step();
    }
    m.w_i32(this.wrapping_add(0x75c /* classCMS_EE::mCmd_sema_id */), id);
}

pub(super) fn run_27db20(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_createcmsthread_27db20_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SemaParam, initCount) == 0x8);
    assert!(core::mem::offset_of!(sor_types::SemaParam, maxCount) == 0x4);
    assert!(core::mem::offset_of!(sor_types::ThreadParam, entry) == 0x4);
    assert!(core::mem::offset_of!(sor_types::ThreadParam, gpReg) == 0x10);
    assert!(core::mem::offset_of!(sor_types::ThreadParam, initPriority) == 0x14);
    assert!(core::mem::offset_of!(sor_types::ThreadParam, stack) == 0x8);
    assert!(core::mem::offset_of!(sor_types::ThreadParam, stackSize) == 0xc);
};

/// `CMST_ReadFile` at `0x27e230` (256 bytes), from `cms_ee/27e230_CMST_ReadFile.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cmst_readfile_27e230(
    g: &mut dyn Guest,
    handle: u32,
    adr: u32,
    sect_idx: u32,
    sect_size: u32,
) -> i32 {
    let mut m = Mem::new(g);
    cmst_readfile_27e230_body(&mut m, handle, adr, sect_idx, sect_size)
}

fn cmst_readfile_27e230_body(
    m: &mut Mem<'_>,
    mut handle: u32,
    mut adr: u32,
    mut sect_idx: u32,
    mut sect_size: u32,
) -> i32 {
    let mut fd: i32 = 0i32;
    let mut size: i32 = 0i32;
    let mut ret: i32 = 0i32;
    m.w_u8(handle.wrapping_add(off!(CMS_BGM_STREAM, CmsStrRno0)), 5u8);
    m.w_u8(handle.wrapping_add(off!(CMS_BGM_STREAM, CmsStrRno1)), 0u8);
    m.w_u16(
        handle.wrapping_add(off!(CMS_BGM_STREAM, CmsStrStatus)),
        1u16,
    );
    if (sect_size == 0u32) {
        if (m.r_i32(handle.wrapping_add(off!(CMS_BGM_STREAM, CmsStrFileID))) < 0i32) {
            fd = {
                let __t1: u32 = handle.wrapping_add(off!(CMS_BGM_STREAM, CmsStrFilename));
                let __t2: i32 = 1i32;
                (m.call(0x114068, &[rt::sx(__t1), __t2 as i64 as u64], &[]).0 as i32)
            };
            size = {
                let __t3: i32 = fd;
                let __t4: i32 = 0i32;
                let __t5: i32 = 2i32;
                (m.call(
                    0x114470,
                    &[__t3 as i64 as u64, __t4 as i64 as u64, __t5 as i64 as u64],
                    &[],
                )
                .0 as i32)
            };
            let _ = {
                let __t6: i32 = fd;
                (m.call(0x1142f8, &[__t6 as i64 as u64], &[]).0 as i32)
            };
            sect_size = (rt::div_s32(size.wrapping_add(0x7ffi32), 0x800i32) as u32);
        } else {
            sect_size = {
                let __a = (({
                    let __a = 0x524180u32.wrapping_add(
                        (m.r_u8(handle.wrapping_add(off!(CMS_BGM_STREAM, CmsStrImageBank))) as u32)
                            .wrapping_mul(4),
                    );
                    m.r_u32(__a)
                })
                .wrapping_add(
                    (m.r_i32(handle.wrapping_add(off!(CMS_BGM_STREAM, CmsStrFileID))) as u32)
                        .wrapping_mul(8),
                ))
                .wrapping_add(4 /* CMS_FILE_ENTRY::mSect_size */);
                m.r_u32(__a)
            };
        }
    }
    ret = {
        let __t7: u32 = m.r_u32(handle.wrapping_add(off!(CMS_BGM_STREAM, CmsLoadHandle)));
        let __t8: u32 = adr;
        let __t9: u32 = sect_idx;
        let __t10: u16 = (sect_size as u16);
        (m.call(
            0x281140,
            &[rt::sx(__t7), rt::sx(__t8), rt::sx(__t9), __t10 as u64],
            &[],
        )
        .0 as i32)
    };
    if (ret != 0i32) {
        {
            let __a = (m.r_u32(handle.wrapping_add(off!(CMS_BGM_STREAM, CmsLoadHandle))))
                .wrapping_add(2 /* CMS_LOAD_HANDLE::mReq */);
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
    }
    return ret;
}

pub(super) fn run_27e230(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(cmst_readfile_27e230_body(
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
    assert!(core::mem::offset_of!(sor_types::CMS_BGM_STREAM, CmsLoadHandle) == 0x4);
    assert!(core::mem::offset_of!(sor_types::CMS_BGM_STREAM, CmsStrFileID) == 0x24);
    assert!(core::mem::offset_of!(sor_types::CMS_BGM_STREAM, CmsStrFilename) == 0x28);
    assert!(core::mem::offset_of!(sor_types::CMS_BGM_STREAM, CmsStrImageBank) == 0x10);
    assert!(core::mem::offset_of!(sor_types::CMS_BGM_STREAM, CmsStrRno0) == 0xc);
    assert!(core::mem::offset_of!(sor_types::CMS_BGM_STREAM, CmsStrRno1) == 0xd);
    assert!(core::mem::offset_of!(sor_types::CMS_BGM_STREAM, CmsStrStatus) == 0xa);
};

/// `Cms_CallRpcIOPServer` at `0x27e560` (192 bytes), from `cms_ee/27e560_Cms_CallRpcIOPServer.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_callrpciopserver_27e560(
    g: &mut dyn Guest,
    command: u32,
    sdata: u32,
    ssize: i32,
    rdata: u32,
    rsize: i32,
) {
    let mut m = Mem::new(g);
    cms_callrpciopserver_27e560_body(&mut m, command, sdata, ssize, rdata, rsize)
}

fn cms_callrpciopserver_27e560_body(
    m: &mut Mem<'_>,
    mut command: u32,
    mut sdata: u32,
    mut ssize: i32,
    mut rdata: u32,
    mut rsize: i32,
) {
    let mut cnt: i32 = 0i32;
    {
        let __t1: u32 = m.r_u32(0x524668u32);
        {
            let _ = m.call(0x10ed20, &[rt::sx(__t1)], &[]);
        }
    };
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !(cnt < 5i32) {
            break;
        }
        if ({
            let __t2: u32 = 0x526960u32;
            let __t3: u32 = command;
            let __t4: i32 = 0i32;
            let __t5: u32 = sdata;
            let __t6: i32 = ssize;
            let __t7: u32 = rdata;
            let __t8: i32 = rsize;
            let __t9: i32 = 0i32;
            let __t10: i32 = 0i32;
            (m.call(
                0x112c28,
                &[
                    rt::sx(__t2),
                    rt::sx(__t3),
                    __t4 as i64 as u64,
                    rt::sx(__t5),
                    __t6 as i64 as u64,
                    rt::sx(__t7),
                    __t8 as i64 as u64,
                    __t9 as i64 as u64,
                    __t10 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        } == 0i32)
        {
            break 'l0;
        }
        cnt = cnt.wrapping_add(1i32);
    }
    {
        let __t11: u32 = m.r_u32(0x524668u32);
        {
            let _ = m.call(0x10ed00, &[rt::sx(__t11)], &[]);
        }
    };
}

pub(super) fn run_27e560(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_callrpciopserver_27e560_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as i32,
            rt_arg(int, 3) as u32,
            rt_arg(int, 4) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `Cms_DvdMain0` at `0x281000` (144 bytes), from `cms_ee/281000_Cms_DvdMain0.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_dvdmain0_281000(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    cms_dvdmain0_281000_body(&mut m)
}

fn cms_dvdmain0_281000_body(m: &mut Mem<'_>) {
    let mut i: i32 = 0i32;
    {
        let __t1: u32 = m.r_u32(0x524668u32);
        {
            let _ = m.call(0x10ed20, &[rt::sx(__t1)], &[]);
        }
    };
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        if ({
            let __t2: u32 = 0x526960u32;
            let __t3: u32 = 0x40000u32;
            let __t4: i32 = 0i32;
            let __t5: u32 = 0x0u32;
            let __t6: i32 = 0i32;
            let __t7: u32 = 0x5248c0u32;
            let __t8: i32 = 96i32;
            let __t9: i32 = 0i32;
            let __t10: i32 = 0i32;
            (m.call(
                0x112c28,
                &[
                    rt::sx(__t2),
                    rt::sx(__t3),
                    __t4 as i64 as u64,
                    rt::sx(__t5),
                    __t6 as i64 as u64,
                    rt::sx(__t7),
                    __t8 as i64 as u64,
                    __t9 as i64 as u64,
                    __t10 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        } == 0i32)
        {
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    {
        let __t11: u32 = m.r_u32(0x524668u32);
        {
            let _ = m.call(0x10ed00, &[rt::sx(__t11)], &[]);
        }
    };
    m.w_u8(0x524667u32, 1u8);
}

pub(super) fn run_281000(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_dvdmain0_281000_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

/// `classCMS_EE::Cms_SysInit` at `0x281870` (848 bytes), from `cms_ee/281870_Cms_SysInit.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn cms_sysinit_281870(
    g: &mut dyn Guest,
    this: u32,
    bgm_num: i32,
    arg2: i32,
    arg3: i32,
    media: u8,
) {
    let mut m = Mem::new(g);
    cms_sysinit_281870_body(&mut m, this, bgm_num, arg2, arg3, media)
}

fn cms_sysinit_281870_body(
    m: &mut Mem<'_>,
    this: u32,
    mut bgm_num: i32,
    mut arg2: i32,
    mut arg3: i32,
    mut media: u8,
) {
    let fp = m.enter(0x18);
    let mut cnt: i32 = 0i32;
    let mut adr: i32 = 0i32;
    let mut size: i32 = 0i32;
    'l0: while ({
        let __t1: u32 = 0x526960u32;
        let __t2: u32 = 0x20030314u32;
        let __t3: i32 = 0i32;
        (super::lcall(
            m,
            fp,
            0x18,
            0x112a48,
            &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
        cnt = 0i32;
        'l1: loop {
            m.step();
            if !(cnt < 0x3e8i32) {
                break;
            }
            ();
            ();
            ();
            ();
            cnt = cnt.wrapping_add(1i32);
        }
    }
    m.w_u8(0x524660u32, media);
    m.w_u8(0x524661u32, 0u8);
    m.w_u8(0x5246b4u32, 1u8);
    m.w_i32((fp + 0).wrapping_add(off!(SemaParam, initCount)), 1i32);
    m.w_i32((fp + 0).wrapping_add(off!(SemaParam, maxCount)), 1i32);
    m.w_u8(0x5246b5u32, (bgm_num as u8));
    m.w_i16(0x5246b6u32, 0x3fffi16);
    m.w_i16(0x5246b8u32, 0x3fffi16);
    m.w_i16(0x5246bau32, 0i16);
    {
        let __a = 0x524668u32;
        let __v = {
            let __t4: u32 = (fp + 0);
            (super::lcall(m, fp, 0x18, 0x10ece0, &[rt::sx(__t4)], &[]).0 as i32)
        };
        m.w_i32(__a, __v);
    }
    size = 0i32;
    adr = 0i32;
    if (bgm_num != 0) {
        adr = ({
            let __t5: i32 = (bgm_num.wrapping_shl(16u32)).wrapping_add(0x2000i32);
            (super::lcall(m, fp, 0x18, 0x117018, &[__t5 as i64 as u64], &[]).0 as u32)
        } as i32);
    }
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !(cnt < 6i32) {
            break;
        }
        m.w_i32(0x524670u32.wrapping_add((cnt as u32).wrapping_mul(4)), adr);
        m.w_i32(
            0x524690u32.wrapping_add((cnt as u32).wrapping_mul(4)),
            0x10000i32,
        );
        size = size.wrapping_add(0x10000i32);
        adr = adr.wrapping_add(0x10000i32);
        cnt = cnt.wrapping_add(1i32);
    }
    m.w_i32(0x5246b0u32, adr);
    m.w_i16(0x4b1cf4u32, 6i16);
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !(cnt < 6i32) {
            break;
        }
        m.w_u8(
            (0x5249a0u32.wrapping_add(8 /* CMS_STREAM_HANDLE::mId */))
                .wrapping_add((cnt as u32).wrapping_mul(0x15cu32)),
            (cnt as u8),
        );
        m.w_u32(
            0x525470u32.wrapping_add((cnt as u32).wrapping_mul(4)),
            0x5249a0u32.wrapping_add((cnt as u32).wrapping_mul(0x15c)),
        );
        cnt = cnt.wrapping_add(1i32);
    }
    m.w_i16(0x4b1cf8u32, 2i16);
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !(cnt < 2i32) {
            break;
        }
        m.w_u8(
            (0x5251d0u32.wrapping_add(8 /* CMS_BGM_HANDLE::mId */))
                .wrapping_add((cnt as u32).wrapping_mul(0x88u32)),
            (cnt as u8),
        );
        m.w_u32(
            0x4b1ce8u32.wrapping_add((cnt as u32).wrapping_mul(4)),
            0x5251d0u32.wrapping_add((cnt as u32).wrapping_mul(0x88)),
        );
        cnt = cnt.wrapping_add(1i32);
    }
    m.w_i16(0x4b1cfcu32, 1i16);
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !(cnt < 1i32) {
            break;
        }
        m.w_u8(
            (0x5252e0u32.wrapping_add(8 /* CMS_VOICE_HANDLE::mId */))
                .wrapping_add((cnt as u32).wrapping_mul(0x188u32)),
            (cnt as u8),
        );
        m.w_u32(
            0x4b1cf0u32.wrapping_add((cnt as u32).wrapping_mul(4)),
            0x5252e0u32.wrapping_add((cnt as u32).wrapping_mul(0x188)),
        );
        cnt = cnt.wrapping_add(1i32);
    }
    m.w_i32(0x4b1ce4u32, 32i32);
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !(cnt < 32i32) {
            break;
        }
        m.w_u32(
            0x524920u32.wrapping_add((cnt as u32).wrapping_mul(4)),
            0x5246c0u32.wrapping_add((cnt as u32).wrapping_mul(0x10)),
        );
        cnt = cnt.wrapping_add(1i32);
    }
    {
        let _ = super::lcall(m, fp, 0x18, 0x281460, &[], &[]);
    };
    let _ = {
        let __t6: i32 = m.r_i32(0x524668u32);
        (super::lcall(m, fp, 0x18, 0x10ed20, &[__t6 as i64 as u64], &[]).0 as i32)
    };
    size = 0i32;
    'l0: loop {
        m.step();
        if !(size < 5i32) {
            break;
        }
        if ({
            let __t7: u32 = 0x526960u32;
            let __t8: u32 = 0x10000u32;
            let __t9: i32 = 0i32;
            let __t10: u32 = 0x524670u32;
            let __t11: i32 = 76i32;
            let __t12: u32 = 0x0u32;
            let __t13: i32 = 0i32;
            let __t14: u32 = 0x0u32;
            let __t15: u32 = 0x0u32;
            (super::lcall(
                m,
                fp,
                0x18,
                0x112c28,
                &[
                    rt::sx(__t7),
                    rt::sx(__t8),
                    __t9 as i64 as u64,
                    rt::sx(__t10),
                    __t11 as i64 as u64,
                    rt::sx(__t12),
                    __t13 as i64 as u64,
                    rt::sx(__t14),
                    rt::sx(__t15),
                ],
                &[],
            )
            .0 as i32)
        } == 0i32)
        {
            break 'l0;
        }
        size = size.wrapping_add(1i32);
    }
    let _ = {
        let __t16: i32 = m.r_i32(0x524668u32);
        (super::lcall(m, fp, 0x18, 0x10ed00, &[__t16 as i64 as u64], &[]).0 as i32)
    };
    if ((media as i32) == 1i32) {
        let _ = {
            let __t17: i32 = 2i32;
            (super::lcall(m, fp, 0x18, 0x121110, &[__t17 as i64 as u64], &[]).0 as i32)
        };
    }
    if ((media as i32) == 0i32) {
        let _ = {
            let __t18: i32 = 1i32;
            (super::lcall(m, fp, 0x18, 0x121110, &[__t18 as i64 as u64], &[]).0 as i32)
        };
    }
    m.leave(fp);
}

pub(super) fn run_281870(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        cms_sysinit_281870_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
            rt_arg(int, 3) as i32,
            rt_arg(int, 4) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::SemaParam, initCount) == 0x8);
    assert!(core::mem::offset_of!(sor_types::SemaParam, maxCount) == 0x4);
};
