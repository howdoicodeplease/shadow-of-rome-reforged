//! Draft translations of `c_snddrv` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSNDDRV::sdTransToIOPSPU_move` at `0x228450` (472 bytes), from `c_snddrv/228450_sdTransToIOPSPU_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn sdtranstoiopspu_move_228450(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    sdtranstoiopspu_move_228450_body(&mut m, this)
}

fn sdtranstoiopspu_move_228450_body(m: &mut Mem<'_>, this: u32) -> i32 {
    's0: {
        match m.r_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno))) {
            0u32 => {
                if (m.r_u32(this.wrapping_add(off!(classSNDDRV, mTrans_data_size))) <= 0x4000u32) {
                    {
                        let __a = this.wrapping_add(off!(classSNDDRV, move_size));
                        let __v = ((m
                            .r_u32(this.wrapping_add(off!(classSNDDRV, mTrans_data_size))))
                        .wrapping_add(63u32)
                            & 0xffffffc0u32);
                        m.w_u32(__a, __v);
                    }
                    m.w_u32(this.wrapping_add(off!(classSNDDRV, end_flg)), 1u32);
                } else {
                    m.w_u32(this.wrapping_add(off!(classSNDDRV, move_size)), 0x4000u32);
                    {
                        let __t1 = this.wrapping_add(off!(classSNDDRV, mTrans_data_size));
                        {
                            let __a = __t1;
                            let __v = (m.r_u32(__t1)).wrapping_sub(0x4000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    m.w_u32(this.wrapping_add(off!(classSNDDRV, end_flg)), 0u32);
                }
                'l1: loop {
                    m.step();
                    'c1: {
                        {
                            let __a = (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, data));
                            let __v = m.r_u32(this.wrapping_add(off!(classSNDDRV, mpTrans_buff)));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, addr));
                            let __v =
                                m.r_u32(this.wrapping_add(off!(classSNDDRV, mTrans_sendAddr)));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, size));
                            let __v = m.r_u32(this.wrapping_add(off!(classSNDDRV, move_size)));
                            m.w_u32(__a, __v);
                        }
                        m.w_u32(
                            (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, mode)),
                            0u32,
                        );
                        {
                            let __t2: i32 = 0i32;
                            {
                                let _ = m.call(0x10ef60, &[__t2 as i64 as u64], &[]);
                            }
                        };
                        {
                            let __a = this.wrapping_add(off!(classSNDDRV, did));
                            let __v = {
                                let __t3: u32 =
                                    this.wrapping_add(0xd80 /* classSNDDRV::mDma */);
                                let __t4: i32 = 1i32;
                                (m.call(0x10f0a0, &[rt::sx(__t3), __t4 as i64 as u64], &[]).0
                                    as u32)
                            };
                            m.w_u32(__a, __v);
                        }
                    }
                    if !(m.r_u32(this.wrapping_add(off!(classSNDDRV, did))) == 0u32) {
                        break;
                    }
                }
                m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 1u32);
            }
            1u32 => {
                if ({
                    let __t5: u32 = m.r_u32(this.wrapping_add(off!(classSNDDRV, did)));
                    (m.call(0x10f080, &[rt::sx(__t5)], &[]).0 as i32)
                } >= 0i32)
                {
                    return 0i32;
                }
                {
                    let __a = 0x504900u32.wrapping_add(8 /* SND_SPU_TRANS::iop_addr */);
                    let __v = m.r_u32(this.wrapping_add(off!(classSNDDRV, mTrans_sendAddr)));
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x504900u32.wrapping_add(0xc /* SND_SPU_TRANS::spu_addr */);
                    let __v = m.r_u32(this.wrapping_add(0x31a8 /* classSNDDRV::mTrans_spuAddr */));
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x504900u32.wrapping_add(0x10 /* SND_SPU_TRANS::size */);
                    let __v = m.r_u32(this.wrapping_add(off!(classSNDDRV, move_size)));
                    m.w_u32(__a, __v);
                }
                {
                    let __a = this.wrapping_add(0x31b4 /* classSNDDRV::mpRet */);
                    let __v = {
                        let __t6: i32 = 0x110000i32;
                        let __t7: u32 = 0x504900u32;
                        (m.call(0x1484c0, &[__t6 as i64 as u64, rt::sx(__t7)], &[]).0 as u32)
                    };
                    m.w_u32(__a, __v);
                }
                if ({
                    let __a = m.r_u32(this.wrapping_add(0x31b4 /* classSNDDRV::mpRet */));
                    m.r_i32(__a)
                } != 0i32)
                {
                    return (-1i32);
                }
                m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 2u32);
            }
            2u32 => {
                if ({
                    let __a = {
                        let __t8: i32 = 0x800000i32;
                        let __t9: i32 = 0i32;
                        (m.call(0x148830, &[__t8 as i64 as u64, __t9 as i64 as u64], &[])
                            .0 as u32)
                    };
                    m.r_i32(__a)
                } == 1i32)
                {
                    m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 3u32);
                }
            }
            3u32 => {
                if ({
                    let __t10: i32 = 0x110000i32;
                    let __t11: i32 = 1i32;
                    (m.call(0x148130, &[__t10 as i64 as u64, __t11 as i64 as u64], &[])
                        .0 as i32)
                } != 0)
                {
                    return 0i32;
                }
                {
                    let __t12 = this.wrapping_add(off!(classSNDDRV, mpTrans_buff));
                    {
                        let __a = __t12;
                        let __v = (m.r_u32(__t12))
                            .wrapping_add(m.r_u32(this.wrapping_add(off!(classSNDDRV, move_size))));
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t13 = this.wrapping_add(0x31a8 /* classSNDDRV::mTrans_spuAddr */);
                    {
                        let __a = __t13;
                        let __v = (m.r_u32(__t13))
                            .wrapping_add(m.r_u32(this.wrapping_add(off!(classSNDDRV, move_size))));
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 0u32);
                return (m.r_u32(this.wrapping_add(off!(classSNDDRV, end_flg))) as i32);
            }
            _ => {}
        }
    }
    return 0i32;
}

pub(super) fn run_228450(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(sdtranstoiopspu_move_228450_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, did) == 0x31d8);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, end_flg) == 0x31dc);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mTrans_data_size) == 0x31a0);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mTrans_sendAddr) == 0x31a4);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, move_size) == 0x31e0);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mpTrans_buff) == 0x31ac);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, tensou_rno) == 0x31d4);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, addr) == 0x4);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, data) == 0x0);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, mode) == 0xc);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, size) == 0x8);
};

/// `classSNDDRV::sdTransToIOP_move` at `0x228630` (280 bytes), from `c_snddrv/228630_sdTransToIOP_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn sdtranstoiop_move_228630(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    sdtranstoiop_move_228630_body(&mut m, this)
}

fn sdtranstoiop_move_228630_body(m: &mut Mem<'_>, this: u32) -> i32 {
    's0: {
        match m.r_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno))) {
            0u32 => {
                if (m.r_u32(this.wrapping_add(off!(classSNDDRV, mTrans_data_size))) <= 0x4000u32) {
                    {
                        let __a = this.wrapping_add(off!(classSNDDRV, move_size));
                        let __v = m.r_u32(this.wrapping_add(off!(classSNDDRV, mTrans_data_size)));
                        m.w_u32(__a, __v);
                    }
                    m.w_u32(this.wrapping_add(off!(classSNDDRV, end_flg)), 1u32);
                } else {
                    m.w_u32(this.wrapping_add(off!(classSNDDRV, move_size)), 0x4000u32);
                    {
                        let __t1 = this.wrapping_add(off!(classSNDDRV, mTrans_data_size));
                        {
                            let __a = __t1;
                            let __v = (m.r_u32(__t1)).wrapping_sub(0x4000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    m.w_u32(this.wrapping_add(off!(classSNDDRV, end_flg)), 0u32);
                }
                'l1: loop {
                    m.step();
                    'c1: {
                        {
                            let __a = (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, data));
                            let __v = m.r_u32(this.wrapping_add(off!(classSNDDRV, mpTrans_buff)));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, addr));
                            let __v =
                                m.r_u32(this.wrapping_add(off!(classSNDDRV, mTrans_sendAddr)));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, size));
                            let __v = m.r_u32(this.wrapping_add(off!(classSNDDRV, move_size)));
                            m.w_u32(__a, __v);
                        }
                        m.w_u32(
                            (this.wrapping_add(0xd80 /* classSNDDRV::mDma */))
                                .wrapping_add(off!(sceSifDmaData, mode)),
                            0u32,
                        );
                        {
                            let __t2: i32 = 0i32;
                            {
                                let _ = m.call(0x10ef60, &[__t2 as i64 as u64], &[]);
                            }
                        };
                        {
                            let __a = this.wrapping_add(off!(classSNDDRV, did));
                            let __v = {
                                let __t3: u32 =
                                    this.wrapping_add(0xd80 /* classSNDDRV::mDma */);
                                let __t4: i32 = 1i32;
                                (m.call(0x10f0a0, &[rt::sx(__t3), __t4 as i64 as u64], &[]).0
                                    as u32)
                            };
                            m.w_u32(__a, __v);
                        }
                    }
                    if !(m.r_u32(this.wrapping_add(off!(classSNDDRV, did))) == 0u32) {
                        break;
                    }
                }
                m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 1u32);
            }
            1u32 => {
                if ({
                    let __t5: u32 = m.r_u32(this.wrapping_add(off!(classSNDDRV, did)));
                    (m.call(0x10f080, &[rt::sx(__t5)], &[]).0 as i32)
                } >= 0i32)
                {
                    return 0i32;
                }
                {
                    let __t6 = this.wrapping_add(off!(classSNDDRV, mpTrans_buff));
                    {
                        let __a = __t6;
                        let __v = (m.r_u32(__t6))
                            .wrapping_add(m.r_u32(this.wrapping_add(off!(classSNDDRV, move_size))));
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t7 = this.wrapping_add(off!(classSNDDRV, mTrans_sendAddr));
                    {
                        let __a = __t7;
                        let __v = (m.r_u32(__t7))
                            .wrapping_add(m.r_u32(this.wrapping_add(off!(classSNDDRV, move_size))));
                        m.w_u32(__a, __v);
                    }
                }
                m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 0u32);
                return (m.r_u32(this.wrapping_add(off!(classSNDDRV, end_flg))) as i32);
            }
            _ => {}
        }
    }
    return 0i32;
}

pub(super) fn run_228630(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(sdtranstoiop_move_228630_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, did) == 0x31d8);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, end_flg) == 0x31dc);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mTrans_data_size) == 0x31a0);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mTrans_sendAddr) == 0x31a4);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, move_size) == 0x31e0);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mpTrans_buff) == 0x31ac);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, tensou_rno) == 0x31d4);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, addr) == 0x4);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, data) == 0x0);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, mode) == 0xc);
    assert!(core::mem::offset_of!(sor_types::sceSifDmaData, size) == 0x8);
};

/// `classSNDDRV::manager` at `0x228f40` (388 bytes), from `c_snddrv/228f40_manager.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn manager_228f40(g: &mut dyn Guest, this: u32) -> u32 {
    let mut m = Mem::new(g);
    manager_228f40_body(&mut m, this)
}

fn manager_228f40_body(m: &mut Mem<'_>, this: u32) -> u32 {
    let mut cnt0: u8 = 0u8;
    let _ = {
        let __t1: u32 = 0x4c8cc0u32;
        let __t2: i32 = 0i32;
        let __t3: u32 = 0x320u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    cnt0 = 48u8;
    'l0: loop {
        m.step();
        'c0: {
            cnt0 = ((cnt0 as i32).wrapping_sub(1i32) as u8);
            m.w_u8(
                ((0x4c8cc0u32.wrapping_add(0x20 /* SND_COM_BUFF::mEntry */))
                    .wrapping_add((cnt0 as u32).wrapping_mul(0x10)))
                .wrapping_add(7 /* SND_COM_ENTRY::mCh */),
                255u8,
            );
        }
        if !(cnt0 != 0) {
            break;
        }
    }
    {
        let (__d, __s) = (0x504c60u32, {
            let __t4: u32 = 0x310000u32;
            let __t5: u32 = 0x0u32;
            (m.call(0x148830, &[rt::sx(__t4), rt::sx(__t5)], &[]).0 as u32)
        });
        m.copy(__d, __s, 0x10);
    }
    {
        let __a = this.wrapping_add(0x31cc /* classSNDDRV::mStat0 */);
        let __v = m.r_u32(0x504c60u32 /* SND_STATUS::m0 */);
        m.w_u32(__a, __v);
    }
    {
        let __a = this.wrapping_add(0x31d0 /* classSNDDRV::mStat1 */);
        let __v = m.r_u32(0x504c60u32.wrapping_add(4 /* SND_STATUS::m4 */));
        m.w_u32(__a, __v);
    }
    {
        let __t6: u32 = this;
        {
            let _ = m.call(0x2290d0, &[rt::sx(__t6)], &[]);
        }
    };
    {
        let __a = this.wrapping_add(0x31cc /* classSNDDRV::mStat0 */);
        let __v = m.r_u32(0x504c60u32 /* SND_STATUS::m0 */);
        m.w_u32(__a, __v);
    }
    {
        let __a = this.wrapping_add(0x31d0 /* classSNDDRV::mStat1 */);
        let __v = m.r_u32(0x504c60u32.wrapping_add(4 /* SND_STATUS::m4 */));
        m.w_u32(__a, __v);
    }
    {
        let __t7: u32 = this;
        {
            let _ = m.call(0x226f50, &[rt::sx(__t7)], &[]);
        }
    };
    if (((m.r_u8(this.wrapping_add(0x3171 /* classSNDDRV::mSdt_req */)) as i32) > 0i32)
        && ({
            let __t8: u32 = this;
            (m.call(0x227210, &[rt::sx(__t8)], &[]).0 as i32)
        } != 0))
    {
        {
            let __a = this.wrapping_add(0x31b4 /* classSNDDRV::mSdt_result */);
            let __v = ({
                let __t9: u32 = 0x300000u32;
                let __t10: u32 = 0x4c8cc0u32;
                (m.call(0x148da0, &[rt::sx(__t9), rt::sx(__t10)], &[]).0 as u32)
            } as u32);
            m.w_u32(__a, __v);
        }
    }
    if ((m.r_u32(this.wrapping_add(0x31c4 /* classSNDDRV::mReq0 */)) != 0)
        || (m.r_u32(this.wrapping_add(0x31c8 /* classSNDDRV::mReq1 */)) != 0))
    {
        {
            let __t11: u32 = m.r_u32(this.wrapping_add(0x31c4 /* classSNDDRV::mReq0 */));
            let __t12: u32 = m.r_u32(this.wrapping_add(0x31c8 /* classSNDDRV::mReq1 */));
            manager_228f40__snd_req_send(m, __t11, __t12)
        };
    }
    m.w_u32(this.wrapping_add(0x31c8 /* classSNDDRV::mReq1 */), 0u32);
    m.w_u32(this.wrapping_add(0x31c4 /* classSNDDRV::mReq0 */), 0u32);
    {
        let _ = m.call(0x147880, &[], &[]);
    };
    if (m.r_u32(this.wrapping_add(0x31b4 /* classSNDDRV::mSdt_result */)) != 0) {
        m.w_u8(this.wrapping_add(0x3171 /* classSNDDRV::mSdt_req */), 0u8);
    }
    {
        let __t13: u32 = this;
        {
            let _ = m.call(0x226b30, &[rt::sx(__t13)], &[]);
        }
    };
    {
        let _ = m.call(0x229bf0, &[], &[]);
    };
    return 0u32;
}

fn manager_228f40__snd_req_send(m: &mut Mem<'_>, mut req0: u32, mut req1: u32) {
    m.w_u32(0x4c8cc0u32.wrapping_add(8 /* SND_COM_BUFF::m8 */), req0);
    m.w_u32(0x4c8cc0u32.wrapping_add(0xc /* SND_COM_BUFF::mc */), req1);
    let _ = {
        let __t1: u32 = 0x320000u32;
        let __t2: u32 = 0x4c8cc0u32;
        (m.call(0x148da0, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
    };
}

pub(super) fn run_228f40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            manager_228f40_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32,
        ),
        Ps2F32::ZERO,
    )
}

/// `classSNDDRV::data_divide_move` at `0x229400` (912 bytes), from `c_snddrv/229400_data_divide_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn data_divide_move_229400(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    data_divide_move_229400_body(&mut m, this)
}

fn data_divide_move_229400_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut Id: i32 = 0i32;
    Id = m.r_i32(this.wrapping_add(0x31c0 /* classSNDDRV::mDivide_id */));
    if (Id == (-1i32)) {
        return 0i32;
    }
    m.w_u32(
        0x4b1cacu32,
        this.wrapping_add((Id.wrapping_mul(72i32) as u32)),
    );
    's0: {
        match ({
            let __a = (m.r_u32(0x4b1cacu32)).wrapping_add(0x20 /* SLOT_MANAGER::mType */);
            m.r_u8(__a)
        } as i32)
        {
            0i32 => {
                return 1i32;
            }
            1i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(off!(classSNDDRV, mDivide_rno))) as i32) {
                        0i32 => {
                            {
                                let __t1: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(8 /* SLOT_MANAGER::m8 */);
                                    m.r_u32(__a)
                                };
                                let __t2: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x10 /* SLOT_MANAGER::m10 */);
                                    m.r_u32(__a)
                                };
                                let __t3: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0xc /* SLOT_MANAGER::mC */);
                                    m.r_u32(__a)
                                };
                                {
                                    let _ = m.call(
                                        0x125ba0,
                                        &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t4: u32 = this;
                                let __t5: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x14 /* SLOT_MANAGER::m14 */);
                                    m.r_u32(__a)
                                };
                                let __t6: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x28 /* SLOT_MANAGER::m28 */);
                                    m.r_u32(__a)
                                };
                                let __t7: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x2c /* SLOT_MANAGER::m2c */);
                                    m.r_u32(__a)
                                };
                                data_divide_move_229400__snddrv_trans_iop_set(
                                    m, __t4, __t5, __t6, __t7,
                                )
                            };
                            {
                                let __t8 = this.wrapping_add(off!(classSNDDRV, mDivide_rno));
                                {
                                    let __a = __t8;
                                    let __v = ((m.r_u8(__t8) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            return (-1i32);
                        }
                        1i32 => {
                            if ({
                                let __t9: u32 = this;
                                (m.call(0x228630, &[rt::sx(__t9)], &[]).0 as i32)
                            } == 1i32)
                            {
                                {
                                    let __t10: u32 = this;
                                    let __t11: u32 = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x18 /* SLOT_MANAGER::m18 */);
                                        m.r_u32(__a)
                                    };
                                    let __t12: u32 =
                                        m.r_u32(this.wrapping_add(0x3198 /* classSNDDRV::m3198 */));
                                    let __t13: u32 = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x34 /* SLOT_MANAGER::m34 */);
                                        m.r_u32(__a)
                                    };
                                    let __t14: u32 = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x30 /* SLOT_MANAGER::m30 */);
                                        m.r_u32(__a)
                                    };
                                    data_divide_move_229400__snddrv_trans_spu_set(
                                        m, __t10, __t11, __t12, __t13, __t14,
                                    )
                                };
                                {
                                    let __t15 = this.wrapping_add(off!(classSNDDRV, mDivide_rno));
                                    {
                                        let __a = __t15;
                                        let __v = ((m.r_u8(__t15) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            }
                            return 1i32;
                        }
                        2i32 => {
                            if ({
                                let __t16: u32 = this;
                                (m.call(0x228450, &[rt::sx(__t16)], &[]).0 as i32)
                            } == 1i32)
                            {
                                {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x24 /* SLOT_MANAGER::m24 */);
                                    let __v = (({
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x34 /* SLOT_MANAGER::m34 */);
                                        m.r_u32(__a)
                                    })
                                    .wrapping_shr(8u32))
                                    .wrapping_add(
                                        ((({
                                            let __a = (m.r_u32(0x4b1cacu32))
                                                .wrapping_add(0x34 /* SLOT_MANAGER::m34 */);
                                            m.r_u32(__a)
                                        } & 255u32)
                                            != 0u32)
                                            as u32),
                                    );
                                    m.w_u32(__a, __v);
                                }
                                {
                                    let __t17: u32 = 0x4c8c00u32 /* SND_LOAD_CMD::mName */;
                                    let __t18: u32 = 0x49f258u32;
                                    {
                                        let _ =
                                            m.call(0x127190, &[rt::sx(__t17), rt::sx(__t18)], &[]);
                                    }
                                };
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x80 /* SND_LOAD_CMD::m80 */);
                                    let __v = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x28 /* SLOT_MANAGER::m28 */);
                                        m.r_u32(__a)
                                    };
                                    m.w_u32(__a, __v);
                                }
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x84 /* SND_LOAD_CMD::m84 */);
                                    let __v =
                                        m.r_u32(this.wrapping_add(0x31b8 /* classSNDDRV::m31b8 */));
                                    m.w_u32(__a, __v);
                                }
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x88 /* SND_LOAD_CMD::m88 */);
                                    let __v = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x30 /* SLOT_MANAGER::m30 */);
                                        m.r_u32(__a)
                                    };
                                    m.w_u32(__a, __v);
                                }
                                m.w_u32(
                                    0x4c8c00u32.wrapping_add(0x8c /* SND_LOAD_CMD::m8c */),
                                    0u32,
                                );
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x90 /* SND_LOAD_CMD::m90 */);
                                    let __v = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(8 /* SLOT_MANAGER::m8 */);
                                        m.r_u32(__a)
                                    };
                                    m.w_u32(__a, __v);
                                }
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x98 /* SND_LOAD_CMD::m98 */);
                                    let __v =
                                        m.r_u32(this.wrapping_add(0x319c /* classSNDDRV::m319c */));
                                    m.w_u32(__a, __v);
                                }
                                let _ = {
                                    let __t19: i32 = (({
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x1f /* SLOT_MANAGER::m1f */);
                                        m.r_i8(__a)
                                    }
                                        as i32)
                                        | 0x90000i32);
                                    let __t20: u32 = 0x4c8c00u32;
                                    (m.call(0x1484c0, &[__t19 as i64 as u64, rt::sx(__t20)], &[])
                                        .0 as u32)
                                };
                                break 's1;
                            }
                            return 1i32;
                        }
                        _ => {}
                    }
                }
            }
            2i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(off!(classSNDDRV, mDivide_rno))) as i32) {
                        0i32 => {
                            {
                                let __t21: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(8 /* SLOT_MANAGER::m8 */);
                                    m.r_u32(__a)
                                };
                                let __t22: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x10 /* SLOT_MANAGER::m10 */);
                                    m.r_u32(__a)
                                };
                                let __t23: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0xc /* SLOT_MANAGER::mC */);
                                    m.r_u32(__a)
                                };
                                {
                                    let _ = m.call(
                                        0x125ba0,
                                        &[rt::sx(__t21), rt::sx(__t22), rt::sx(__t23)],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t24: u32 = this;
                                let __t25: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x14 /* SLOT_MANAGER::m14 */);
                                    m.r_u32(__a)
                                };
                                let __t26: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x28 /* SLOT_MANAGER::m28 */);
                                    m.r_u32(__a)
                                };
                                let __t27: u32 = {
                                    let __a = (m.r_u32(0x4b1cacu32))
                                        .wrapping_add(0x2c /* SLOT_MANAGER::m2c */);
                                    m.r_u32(__a)
                                };
                                data_divide_move_229400__snddrv_trans_iop_set(
                                    m, __t24, __t25, __t26, __t27,
                                )
                            };
                            {
                                let __t28 = this.wrapping_add(off!(classSNDDRV, mDivide_rno));
                                {
                                    let __a = __t28;
                                    let __v = ((m.r_u8(__t28) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            return (-1i32);
                        }
                        1i32 => {
                            if ({
                                let __t29: u32 = this;
                                (m.call(0x228630, &[rt::sx(__t29)], &[]).0 as i32)
                            } == 1i32)
                            {
                                {
                                    let __t30: u32 = this;
                                    let __t31: u32 = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x18 /* SLOT_MANAGER::m18 */);
                                        m.r_u32(__a)
                                    };
                                    let __t32: u32 =
                                        m.r_u32(this.wrapping_add(0x3198 /* classSNDDRV::m3198 */));
                                    let __t33: u32 = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x34 /* SLOT_MANAGER::m34 */);
                                        m.r_u32(__a)
                                    };
                                    let __t34: u32 = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x30 /* SLOT_MANAGER::m30 */);
                                        m.r_u32(__a)
                                    };
                                    data_divide_move_229400__snddrv_trans_spu_set(
                                        m, __t30, __t31, __t32, __t33, __t34,
                                    )
                                };
                                {
                                    let __t35 = this.wrapping_add(off!(classSNDDRV, mDivide_rno));
                                    {
                                        let __a = __t35;
                                        let __v = ((m.r_u8(__t35) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            }
                            return 1i32;
                        }
                        2i32 => {
                            if ({
                                let __t36: u32 = this;
                                (m.call(0x228450, &[rt::sx(__t36)], &[]).0 as i32)
                            } == 1i32)
                            {
                                {
                                    let __t37 =
                                        this.wrapping_add(0x3180 /* classSNDDRV::m3180 */);
                                    {
                                        let __a = __t37;
                                        let __v = (m.r_u32(__t37)).wrapping_add(
                                            ({
                                                let __a = (m.r_u32(0x4b1cacu32)).wrapping_add(
                                                    0x24, /* SLOT_MANAGER::m24 */
                                                );
                                                m.r_u32(__a)
                                            })
                                            .wrapping_shl(8u32),
                                        );
                                        m.w_u32(__a, __v);
                                    }
                                }
                                {
                                    let __t38 =
                                        this.wrapping_add(0x317c /* classSNDDRV::m317c */);
                                    {
                                        let __a = __t38;
                                        let __v = (m.r_u32(__t38)).wrapping_sub({
                                            let __a = (m.r_u32(0x4b1cacu32))
                                                .wrapping_add(0x24 /* SLOT_MANAGER::m24 */);
                                            m.r_u32(__a)
                                        });
                                        m.w_u32(__a, __v);
                                    }
                                }
                                {
                                    let __t39 = this
                                        .wrapping_add(0x3176 /* classSNDDRV::mDivide_cnt */);
                                    {
                                        let __a = __t39;
                                        let __v = ((m.r_u8(__t39) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                {
                                    let __t40: u32 = 0x4c8c00u32 /* SND_LOAD_CMD::mName */;
                                    let __t41: u32 = 0x49f270u32;
                                    {
                                        let _ =
                                            m.call(0x127190, &[rt::sx(__t40), rt::sx(__t41)], &[]);
                                    }
                                };
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x80 /* SND_LOAD_CMD::m80 */);
                                    let __v = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x28 /* SLOT_MANAGER::m28 */);
                                        m.r_u32(__a)
                                    };
                                    m.w_u32(__a, __v);
                                }
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x84 /* SND_LOAD_CMD::m84 */);
                                    let __v =
                                        m.r_u32(this.wrapping_add(0x31b8 /* classSNDDRV::m31b8 */));
                                    m.w_u32(__a, __v);
                                }
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x88 /* SND_LOAD_CMD::m88 */);
                                    let __v = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x30 /* SLOT_MANAGER::m30 */);
                                        m.r_u32(__a)
                                    };
                                    m.w_u32(__a, __v);
                                }
                                m.w_u32(
                                    0x4c8c00u32.wrapping_add(0x8c /* SND_LOAD_CMD::m8c */),
                                    0u32,
                                );
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x90 /* SND_LOAD_CMD::m90 */);
                                    let __v = {
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(8 /* SLOT_MANAGER::m8 */);
                                        m.r_u32(__a)
                                    };
                                    m.w_u32(__a, __v);
                                }
                                {
                                    let __a =
                                        0x4c8c00u32.wrapping_add(0x98 /* SND_LOAD_CMD::m98 */);
                                    let __v =
                                        m.r_u32(this.wrapping_add(0x319c /* classSNDDRV::m319c */));
                                    m.w_u32(__a, __v);
                                }
                                let _ = {
                                    let __t42: i32 = (({
                                        let __a = (m.r_u32(0x4b1cacu32))
                                            .wrapping_add(0x1f /* SLOT_MANAGER::m1f */);
                                        m.r_i8(__a)
                                    }
                                        as i32)
                                        | 0x90000i32);
                                    let __t43: u32 = 0x4c8c00u32;
                                    (m.call(0x1484c0, &[__t42 as i64 as u64, rt::sx(__t43)], &[])
                                        .0 as u32)
                                };
                                break 's1;
                            }
                            return 1i32;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    return 0i32;
}

fn data_divide_move_229400__snddrv_trans_spu_set(
    m: &mut Mem<'_>,
    this: u32,
    mut buff: u32,
    mut send: u32,
    mut size: u32,
    mut spu: u32,
) {
    m.w_u32(this.wrapping_add(off!(classSNDDRV, mpTrans_buff)), buff);
    m.w_u32(this.wrapping_add(off!(classSNDDRV, mTrans_sendAddr)), send);
    m.w_u32(this.wrapping_add(off!(classSNDDRV, mTrans_data_size)), size);
    m.w_u32(
        this.wrapping_add(0x31a8 /* classSNDDRV::mTrans_spuAddr */),
        spu,
    );
    m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 0u32);
}

fn data_divide_move_229400__snddrv_trans_iop_set(
    m: &mut Mem<'_>,
    this: u32,
    mut buff: u32,
    mut send: u32,
    mut size: u32,
) {
    m.w_u32(this.wrapping_add(off!(classSNDDRV, mpTrans_buff)), buff);
    m.w_u32(this.wrapping_add(off!(classSNDDRV, mTrans_sendAddr)), send);
    m.w_u32(this.wrapping_add(off!(classSNDDRV, mTrans_data_size)), size);
    m.w_u32(this.wrapping_add(off!(classSNDDRV, tensou_rno)), 0u32);
}

pub(super) fn run_229400(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(data_divide_move_229400_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mDivide_rno) == 0x3175);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mTrans_data_size) == 0x31a0);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mTrans_sendAddr) == 0x31a4);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, mpTrans_buff) == 0x31ac);
    assert!(core::mem::offset_of!(sor_types::classSNDDRV, tensou_rno) == 0x31d4);
};

/// `classSNDDRV::set_mastervol` at `0x229890` (172 bytes), from `c_snddrv/229890_set_mastervol.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_mastervol_229890(
    g: &mut dyn Guest,
    this: u32,
    se_m_vol: i32,
    sq_m_vol: i32,
    cd_m_vol: i32,
) {
    let mut m = Mem::new(g);
    set_mastervol_229890_body(&mut m, this, se_m_vol, sq_m_vol, cd_m_vol)
}

fn set_mastervol_229890_body(
    m: &mut Mem<'_>,
    this: u32,
    mut se_m_vol: i32,
    mut sq_m_vol: i32,
    mut cd_m_vol: i32,
) {
    if ((se_m_vol >= 0i32) && (se_m_vol < 0x100i32)) {
        {
            let __a = this.wrapping_add(0x316f);
            let __v = m.r_u8(this.wrapping_add(0x316c));
            m.w_u8(__a, __v);
        }
        m.w_i8(this.wrapping_add(0x316c), (se_m_vol as i8));
        m.w_i32(0x4c8cc8u32, se_m_vol);
        let _ = {
            let __t1: i32 = 0x230000i32;
            let __t2: i32 = (0x4c8cc0u32 as i32);
            (m.call(0x148da0, &[__t1 as i64 as u64, __t2 as i64 as u64], &[])
                .0 as i32)
        };
    }
    if ((sq_m_vol >= 0i32) && (sq_m_vol < 0x100i32)) {
        m.w_i8(this.wrapping_add(0x316d), (sq_m_vol as i8));
    }
    if ((cd_m_vol >= 0i32) && (cd_m_vol < 0x100i32)) {
        m.w_i8(this.wrapping_add(0x316e), (cd_m_vol as i8));
    }
    {
        let __t3: u32 = 0x504cc0u32;
        {
            let _ = m.call(0x22c070, &[rt::sx(__t3)], &[]);
        }
    };
    return;
}

pub(super) fn run_229890(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        set_mastervol_229890_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
            rt_arg(int, 3) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classSNDDRV::set_effect` at `0x229940` (128 bytes), from `c_snddrv/229940_set_effect.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_effect_229940(g: &mut dyn Guest, this: u32, a: u32, b: u32, c: u32, d: u32) {
    let mut m = Mem::new(g);
    set_effect_229940_body(&mut m, this, a, b, c, d)
}

fn set_effect_229940_body(
    m: &mut Mem<'_>,
    this: u32,
    mut a: u32,
    mut b: u32,
    mut c: u32,
    mut d: u32,
) {
    if ((a & 255u32) == 0u32) {
        m.w_i32(0x4c8cc8u32, 0i32);
    } else {
        m.w_i32(0x4c8cc8u32, 1i32);
    }
    m.w_i32(0x4c8cccu32, (b as i32));
    m.w_i32(0x4c8cd0u32, (c.wrapping_shl(8u32) as i32));
    m.w_i32(0x4c8cd4u32, (d.wrapping_shl(8u32) as i32));
    if ((a & 0x80000000u32) != 0u32) {
        m.w_i32(0x4c8cd8u32, 0i32);
    } else {
        m.w_i32(0x4c8cd8u32, 1i32);
    }
    {
        let __t1: u32 = 0x140000u32;
        let __t2: u32 = 0x4c8cc0u32;
        {
            let _ = m.call(0x148830, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
}

pub(super) fn run_229940(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        set_effect_229940_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
            rt_arg(int, 4) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `classSNDDRV::drv_init` at `0x2299c0` (552 bytes), from `c_snddrv/2299c0_drv_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn drv_init_2299c0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    drv_init_2299c0_body(&mut m, this)
}

fn drv_init_2299c0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x100);
    let mut cnt0: u32 = 0u32;
    {
        let _ = m.call(0x1491a0, &[], &[]);
    };
    {
        let __t1: i32 = 10i32;
        let __t2: i32 = 0x1000i32;
        {
            let _ = m.call(0x148e70, &[__t1 as i64 as u64, __t2 as i64 as u64], &[]);
        }
    };
    {
        let __t3: i32 = 1i32;
        let __t4: i32 = 0x1000i32;
        {
            let _ = m.call(0x147d10, &[__t3 as i64 as u64, __t4 as i64 as u64], &[]);
        }
    };
    m.w_u16(
        0x4c8bc0u32.wrapping_add(0x1a /* arg_cpdriverthread::comod */),
        0u16,
    );
    m.w_i32(0x4c8bc0u32 /* arg_cpdriverthread::c0e */, 0x1ffffi32);
    m.w_i32(
        0x4c8bc0u32.wrapping_add(4 /* arg_cpdriverthread::c1e */),
        0x1fffffi32,
    );
    m.w_i32(
        0x4c8bc0u32.wrapping_add(8 /* arg_cpdriverthread::iflg */),
        1i32,
    );
    m.w_i32(
        0x4c8bc0u32.wrapping_add(0xc /* arg_cpdriverthread::tspc */),
        0x1047i32,
    );
    m.w_u16(
        0x4c8bc0u32.wrapping_add(0x10 /* arg_cpdriverthread::dth */),
        27u16,
    );
    m.w_u16(
        0x4c8bc0u32.wrapping_add(0x18 /* arg_cpdriverthread::adsth */),
        23u16,
    );
    m.w_u16(
        0x4c8bc0u32.wrapping_add(0x12 /* arg_cpdriverthread::crth */),
        27u16,
    );
    m.w_u16(
        0x4c8bc0u32.wrapping_add(0x14 /* arg_cpdriverthread::cr2th */),
        27u16,
    );
    m.w_u16(
        0x4c8bc0u32.wrapping_add(0x16 /* arg_cpdriverthread::weth */),
        27u16,
    );
    'l0: while ({
        let __t5: u32 = 0x49f280u32;
        let __t8: i32 = ({
            let __t6: u32 = (fp + 0);
            let __t7: u32 = 0x4c8bc0u32;
            (m.call(0x149290, &[rt::sx(__t6), rt::sx(__t7)], &[]).0 as i8)
        } as i32);
        let __t9: u32 = (fp + 0);
        (m.call(
            0x117ee0,
            &[rt::sx(__t5), __t8 as i64 as u64, rt::sx(__t9)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    'l0: while ({
        let __t10: u32 = 0x49f2a0u32;
        let __t11: i32 = 0i32;
        let __t12: u32 = 0x0u32;
        (m.call(
            0x117ee0,
            &[rt::sx(__t10), __t11 as i64 as u64, rt::sx(__t12)],
            &[],
        )
        .0 as i32)
    } < 0i32)
    {
        m.step();
    }
    {
        let _ = m.call(0x148fc0, &[], &[]);
    };
    {
        let _ = m.call(0x148f40, &[], &[]);
    };
    m.w_i32(0x4c8cc0u32.wrapping_add(8 /* SND_IOP_STAT::m8 */), 0i32);
    let _ = {
        let __t13: u32 = 0x70000u32;
        let __t14: u32 = 0x4c8cc0u32;
        (m.call(0x148830, &[rt::sx(__t13), rt::sx(__t14)], &[]).0 as u32)
    };
    m.w_i32(this.wrapping_add(0x31c4 /* classSNDDRV::m31c4 */), 0i32);
    m.w_i32(this.wrapping_add(0x31c8 /* classSNDDRV::m31c8 */), 0i32);
    let _ = {
        let __t15: u32 = 0x4c8cc0u32;
        let __t16: i32 = 0i32;
        let __t17: u32 = 0x320u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t15), __t16 as i64 as u64, rt::sx(__t17)],
            &[],
        )
        .0 as u32)
    };
    cnt0 = 48u32;
    'l0: loop {
        m.step();
        'c0: {
            cnt0 = cnt0.wrapping_sub(1u32);
            m.w_u8(
                ((0x4c8cc0u32.wrapping_add(0x20 /* SND_IOP_STAT::mVch */))
                    .wrapping_add(cnt0.wrapping_mul(0x10)))
                .wrapping_add(7 /* SND_IOP_VCH::mStatus */),
                255u8,
            );
        }
        if !(cnt0 != 0) {
            break;
        }
    }
    m.w_i32(
        this.wrapping_add(0x3190 /* classSNDDRV::m3190 */),
        0x2710i32,
    );
    cnt0 = 4u32;
    'l0: loop {
        m.step();
        'c0: {
            cnt0 = cnt0.wrapping_sub(1u32);
            m.w_i32(
                (this.wrapping_add(0x2f90 /* classSNDDRV::mStrm */))
                    .wrapping_add(cnt0.wrapping_mul(0x10)), /* SND_STRM::m0 */
                0i32,
            );
        }
        if !(cnt0 != 0) {
            break;
        }
    }
    {
        let __t18: u32 = 0x523f00u32;
        let __t19: i32 = 6i32;
        let __t20: i32 = 1i32;
        let __t21: i32 = 2i32;
        let __t22: u8 = 1u8;
        {
            let _ = m.call(
                0x281870,
                &[
                    rt::sx(__t18),
                    __t19 as i64 as u64,
                    __t20 as i64 as u64,
                    __t21 as i64 as u64,
                    __t22 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t23: u32 = 0x523f00u32;
        let __t24: u8 = 0u8;
        let __t25: u32 = 0x49f2c0u32;
        let __t26: u32 = 0x45b1a0u32;
        let __t27: u32 = 0x0u32;
        {
            let _ = m.call(
                0x2815b0,
                &[
                    rt::sx(__t23),
                    __t24 as u64,
                    rt::sx(__t25),
                    rt::sx(__t26),
                    rt::sx(__t27),
                ],
                &[],
            );
        }
    };
    {
        let __t28: u32 = 0x523f00u32;
        let __t29: u8 = 1u8;
        let __t30: u32 = 0x49f2d0u32;
        let __t31: u32 = 0x45c510u32;
        let __t32: u32 = 0x0u32;
        {
            let _ = m.call(
                0x2815b0,
                &[
                    rt::sx(__t28),
                    __t29 as u64,
                    rt::sx(__t30),
                    rt::sx(__t31),
                    rt::sx(__t32),
                ],
                &[],
            );
        }
    };
    {
        let __t33: u32 = 0x523f00u32;
        let __t34: u8 = 2u8;
        let __t35: u32 = 0x49f2e0u32;
        let __t36: u32 = 0x45c600u32;
        let __t37: u32 = 0x0u32;
        {
            let _ = m.call(
                0x2815b0,
                &[
                    rt::sx(__t33),
                    __t34 as u64,
                    rt::sx(__t35),
                    rt::sx(__t36),
                    rt::sx(__t37),
                ],
                &[],
            );
        }
    };
    m.w_i32(this.wrapping_add(0x31bc /* classSNDDRV::m31bc */), 0i32);
    m.leave(fp);
}

pub(super) fn run_2299c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        drv_init_2299c0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}
