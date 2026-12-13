//! Draft translations of `c_memcd` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classMEMCARD::mcd_sys_mkdir` at `0x137a60` (404 bytes), from `c_memcd/137a60_mcd_sys_mkdir.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_mkdir_137a60(g: &mut dyn Guest, this: u32, port: i32, slot: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_mkdir_137a60_body(&mut m, this, port, slot)
}

fn mcd_sys_mkdir_137a60_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut slot: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = port;
                let __t6: i32 = slot;
                let __t7: u32 = 0x498bd0u32;
                (m.call(
                    0x121740,
                    &[__t5 as i64 as u64, __t6 as i64 as u64, rt::sx(__t7)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t8 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t8;
                        let __v = (m.r_i32(__t8)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t9: i32 = 1i32;
                let __t10: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t11: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t9 as i64 as u64, rt::sx(__t10), rt::sx(__t11)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        0i32 | -2i32 | -3i32 | -4i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t12 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t12;
                                        let __v = ((m.r_u8(__t12) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_137a60(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_mkdir_137a60_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_chgdir` at `0x137c00` (396 bytes), from `c_memcd/137c00_mcd_sys_chgdir.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_chgdir_137c00(g: &mut dyn Guest, this: u32, port: i32, slot: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_chgdir_137c00_body(&mut m, this, port, slot)
}

fn mcd_sys_chgdir_137c00_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut slot: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = port;
                let __t6: i32 = slot;
                let __t7: u32 = pMc.wrapping_add(off!(MCD_INFO, path));
                let __t8: u32 = 0x0u32;
                (m.call(
                    0x122148,
                    &[
                        __t5 as i64 as u64,
                        __t6 as i64 as u64,
                        rt::sx(__t7),
                        rt::sx(__t8),
                    ],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t9 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t9;
                        let __v = (m.r_i32(__t9)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t10: i32 = 1i32;
                let __t11: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t12: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t10 as i64 as u64, rt::sx(__t11), rt::sx(__t12)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        0i32 | -2i32 | -4i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t13 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t13;
                                        let __v = ((m.r_u8(__t13) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_137c00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_chgdir_137c00_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, path) == 0x18);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_getdir` at `0x137d90` (412 bytes), from `c_memcd/137d90_mcd_sys_getdir.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_getdir_137d90(g: &mut dyn Guest, this: u32, port: i32, slot: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_getdir_137d90_body(&mut m, this, port, slot)
}

fn mcd_sys_getdir_137d90_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut slot: i32) -> i32 {
    let fp = m.enter(0x100);
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __r = 1i32;
                    m.leave(fp);
                    return __r;
                }
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            let _ = {
                let __t5: u32 = (fp + 0);
                let __t6: u32 = pMc.wrapping_add(off!(MCD_INFO, path));
                (m.call(0x127870, &[rt::sx(__t5), rt::sx(__t6)], &[]).0 as u32)
            };
            let _ = {
                let __t7: u32 = (fp + 0);
                let __t8: u32 = 0x498be0u32;
                (m.call(0x127468, &[rt::sx(__t7), rt::sx(__t8)], &[]).0 as u32)
            };
            if ({
                let __t9: i32 = port;
                let __t10: i32 = slot;
                let __t11: u32 = (fp + 0);
                let __t12: u32 = 0u32;
                let __t13: i32 = 32i32;
                let __t14: u32 = m.r_u32(pMc.wrapping_add(0x58 /* MCD_INFO::mpTable */));
                (m.call(
                    0x121f68,
                    &[
                        __t9 as i64 as u64,
                        __t10 as i64 as u64,
                        rt::sx(__t11),
                        rt::sx(__t12),
                        __t13 as i64 as u64,
                        rt::sx(__t14),
                    ],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t15 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t15;
                        let __v = (m.r_i32(__t15)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t16: i32 = 1i32;
                let __t17: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t18: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t16 as i64 as u64, rt::sx(__t17), rt::sx(__t18)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                if (m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) >= (-6i32)) {
                    m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                    {
                        let __a = pMc.wrapping_add(0x5c /* MCD_INFO::mDir_num */);
                        let __v = m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        m.w_i32(__a, __v);
                    }
                    m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                    {
                        let __r = 0i32;
                        m.leave(fp);
                        return __r;
                    }
                }
                if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                    m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                    {
                        let __t19 = this.wrapping_add(off!(classMEMCARD, mRetry));
                        {
                            let __a = __t19;
                            let __v = ((m.r_u8(__t19) as i32).wrapping_sub(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                } else {
                    m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                    m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                    {
                        let __r = 0i32;
                        m.leave(fp);
                        return __r;
                    }
                }
                m.w_i32(pMc.wrapping_add(0x5c /* MCD_INFO::mDir_num */), (-1i32));
            }
            break 's0;
        }
    }
    {
        let __r = 1i32;
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_137d90(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_getdir_137d90_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, path) == 0x18);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_write` at `0x137f30` (404 bytes), from `c_memcd/137f30_mcd_sys_write.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_write_137f30(g: &mut dyn Guest, this: u32, port: i32, _arg1: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_write_137f30_body(&mut m, this, port, _arg1)
}

fn mcd_sys_write_137f30_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut _arg1: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = m.r_i32(pMc.wrapping_add(0x64 /* MCD_INFO::fd */));
                let __t6: u32 = m.r_u32(this.wrapping_add(0x18 /* classMEMCARD::mpBuf */));
                let __t7: u32 = (m.r_i32(this.wrapping_add(0x1c /* classMEMCARD::mSize */)) as u32);
                (m.call(
                    0x121ae0,
                    &[__t5 as i64 as u64, rt::sx(__t6), rt::sx(__t7)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t8 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t8;
                        let __v = (m.r_i32(__t8)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t9: i32 = 1i32;
                let __t10: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t11: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t9 as i64 as u64, rt::sx(__t10), rt::sx(__t11)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                if (m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) >= 0i32) {
                    m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                    m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                    return 0i32;
                }
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        -3i32 | -4i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t12 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t12;
                                        let __v = ((m.r_u8(__t12) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_137f30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_write_137f30_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_read` at `0x1380d0` (388 bytes), from `c_memcd/1380d0_mcd_sys_read.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_read_1380d0(g: &mut dyn Guest, this: u32, port: i32, _arg1: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_read_1380d0_body(&mut m, this, port, _arg1)
}

fn mcd_sys_read_1380d0_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut _arg1: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = m.r_i32(pMc.wrapping_add(0x64 /* MCD_INFO::fd */));
                let __t6: u32 = m.r_u32(this.wrapping_add(0x18 /* classMEMCARD::mpBuf */));
                let __t7: u32 = (m.r_i32(this.wrapping_add(0x1c /* classMEMCARD::mSize */)) as u32);
                (m.call(
                    0x1219c8,
                    &[__t5 as i64 as u64, rt::sx(__t6), rt::sx(__t7)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t8 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t8;
                        let __v = (m.r_i32(__t8)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t9: i32 = 1i32;
                let __t10: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t11: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t9 as i64 as u64, rt::sx(__t10), rt::sx(__t11)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                if (m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) >= 0i32) {
                    m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                    m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                    return 0i32;
                }
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        -3i32 | -4i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t12 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t12;
                                        let __v = ((m.r_u8(__t12) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_1380d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_read_1380d0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_seek` at `0x138260` (380 bytes), from `c_memcd/138260_mcd_sys_seek.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_seek_138260(g: &mut dyn Guest, this: u32, port: i32, _arg1: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_seek_138260_body(&mut m, this, port, _arg1)
}

fn mcd_sys_seek_138260_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut _arg1: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = m.r_i32(pMc.wrapping_add(0x64 /* MCD_INFO::fd */));
                let __t6: u32 = (m.r_i32(this.wrapping_add(4 /* classMEMCARD::mOffset */)) as u32);
                let __t7: i32 = m.r_i32(this.wrapping_add(8 /* classMEMCARD::mOrigin */));
                (m.call(
                    0x121838,
                    &[__t5 as i64 as u64, rt::sx(__t6), __t7 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t8 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t8;
                        let __v = (m.r_i32(__t8)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t9: i32 = 1i32;
                let __t10: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t11: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t9 as i64 as u64, rt::sx(__t10), rt::sx(__t11)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                if (m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) >= 0i32) {
                    m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                    m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                    return 0i32;
                }
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        -4i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t12 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t12;
                                        let __v = ((m.r_u8(__t12) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_138260(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_seek_138260_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_close` at `0x1383e0` (356 bytes), from `c_memcd/1383e0_mcd_sys_close.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_close_1383e0(g: &mut dyn Guest, this: u32, port: i32, _arg1: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_close_1383e0_body(&mut m, this, port, _arg1)
}

fn mcd_sys_close_1383e0_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut _arg1: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = m.r_i32(pMc.wrapping_add(0x64 /* MCD_INFO::fd */));
                (m.call(0x121778, &[__t5 as i64 as u64], &[]).0 as i32)
            } == 0i32)
            {
                {
                    let __t6 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t6;
                        let __v = (m.r_i32(__t6)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t7: i32 = 1i32;
                let __t8: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t9: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t7 as i64 as u64, rt::sx(__t8), rt::sx(__t9)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        0i32 | -4i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t10 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t10;
                                        let __v = ((m.r_u8(__t10) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_1383e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_close_1383e0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_open` at `0x138550` (460 bytes), from `c_memcd/138550_mcd_sys_open.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_open_138550(g: &mut dyn Guest, this: u32, port: i32, slot: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_open_138550_body(&mut m, this, port, slot)
}

fn mcd_sys_open_138550_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut slot: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            let _ = {
                let __t5: u32 = 0x4bf8c0u32;
                let __t6: u32 = pMc.wrapping_add(off!(MCD_INFO, path));
                (m.call(0x127870, &[rt::sx(__t5), rt::sx(__t6)], &[]).0 as u32)
            };
            let _ = {
                let __t7: u32 = 0x4bf8c0u32;
                let __t8: u32 = this.wrapping_add(0x20 /* classMEMCARD::mName */);
                (m.call(0x127468, &[rt::sx(__t7), rt::sx(__t8)], &[]).0 as u32)
            };
            if ({
                let __t9: i32 = port;
                let __t10: i32 = slot;
                let __t11: u32 = 0x4bf8c0u32;
                let __t12: i32 = (m.r_u16(this.wrapping_add(2 /* classMEMCARD::mMode */)) as i32);
                (m.call(
                    0x121618,
                    &[
                        __t9 as i64 as u64,
                        __t10 as i64 as u64,
                        rt::sx(__t11),
                        __t12 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t13 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t13;
                        let __v = (m.r_i32(__t13)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t14: i32 = 1i32;
                let __t15: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t16: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t14 as i64 as u64, rt::sx(__t15), rt::sx(__t16)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                if (m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) >= 0i32) {
                    m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                    m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                    {
                        let __a = pMc.wrapping_add(0x64 /* MCD_INFO::fd */);
                        let __v = m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        m.w_i32(__a, __v);
                    }
                    return 0i32;
                }
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        -4i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t17 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t17;
                                        let __v = ((m.r_u8(__t17) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return 0i32;
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_138550(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_open_138550_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, path) == 0x18);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_format` at `0x138720` (372 bytes), from `c_memcd/138720_mcd_sys_format.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_format_138720(g: &mut dyn Guest, this: u32, port: i32, slot: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_format_138720_body(&mut m, this, port, slot)
}

fn mcd_sys_format_138720_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut slot: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mInfo */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc /* MCD_INFO::mStep */) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if !({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(4 /* MCD_INFO::mCmd */);
                let __t3: u32 = pMc.wrapping_add(0x10 /* MCD_INFO::mResult */);
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } != 0)
            {
                return 1i32;
            }
            {
                let __t4 = pMc /* MCD_INFO::mStep */;
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 10u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = port;
                let __t6: i32 = slot;
                (m.call(0x122288, &[__t5 as i64 as u64, __t6 as i64 as u64], &[])
                    .0 as i32)
            } == 0i32)
            {
                {
                    let __t7 = pMc /* MCD_INFO::mStep */;
                    {
                        let __a = __t7;
                        let __v = (m.r_i32(__t7)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t8: i32 = 1i32;
                let __t9: u32 = pMc.wrapping_add(4 /* MCD_INFO::mCmd */);
                let __t10: u32 = pMc.wrapping_add(0x10 /* MCD_INFO::mResult */);
                (m.call(
                    0x121c58,
                    &[__t8 as i64 as u64, rt::sx(__t9), rt::sx(__t10)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                's1: {
                    match m.r_i32(pMc.wrapping_add(0x10 /* MCD_INFO::mResult */)) {
                        0i32 => {
                            m.w_i32(pMc /* MCD_INFO::mStep */, 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(0x10 /* MCD_INFO::mResult */));
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc /* MCD_INFO::mStep */, 1i32);
                                {
                                    let __t11 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t11;
                                        let __v = ((m.r_u8(__t11) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            } else {
                                m.w_i32(pMc /* MCD_INFO::mStep */, 0i32);
                                m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                                return m.r_i32(pMc.wrapping_add(0x10 /* MCD_INFO::mResult */));
                            }
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_138720(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_format_138720_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_info` at `0x1388a0` (396 bytes), from `c_memcd/1388a0_mcd_sys_info.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_info_1388a0(g: &mut dyn Guest, this: u32, port: i32, slot: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_info_1388a0_body(&mut m, this, port, slot)
}

fn mcd_sys_info_1388a0_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut slot: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    's0: {
        let __entry: usize = match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, r_no))) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if ({
                let __t1: i32 = 1i32;
                let __t2: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t1 as i64 as u64, rt::sx(__t2), rt::sx(__t3)],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                return 1i32;
            }
            {
                let __t4 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                {
                    let __a = __t4;
                    let __v = (m.r_i32(__t4)).wrapping_add(1i32);
                    m.w_i32(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 1u8);
            m.w_u8(this.wrapping_add(off!(classMEMCARD, mRetry)), 5u8);
        }
        if __entry <= 1 {
            if ({
                let __t5: i32 = port;
                let __t6: i32 = slot;
                let __t7: u32 = pMc.wrapping_add(off!(MCD_INFO, type_));
                let __t8: u32 = pMc.wrapping_add(0xc /* MCD_INFO::free */);
                let __t9: u32 = pMc.wrapping_add(off!(MCD_INFO, format));
                (m.call(
                    0x121d78,
                    &[
                        __t5 as i64 as u64,
                        __t6 as i64 as u64,
                        rt::sx(__t7),
                        rt::sx(__t8),
                        rt::sx(__t9),
                    ],
                    &[],
                )
                .0 as i32)
            } == 0i32)
            {
                {
                    let __t10 = pMc.wrapping_add(off!(MCD_INFO, r_no));
                    {
                        let __a = __t10;
                        let __v = (m.r_i32(__t10)).wrapping_add(1i32);
                        m.w_i32(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __t11: i32 = 1i32;
                let __t12: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
                let __t13: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
                (m.call(
                    0x121c58,
                    &[__t11 as i64 as u64, rt::sx(__t12), rt::sx(__t13)],
                    &[],
                )
                .0 as i32)
            } == 1i32)
            {
                's1: {
                    match m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result))) {
                        0i32 | -1i32 => {
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                        _ => {
                            if (m.r_u8(this.wrapping_add(off!(classMEMCARD, mRetry))) != 0) {
                                m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 1i32);
                                {
                                    let __t14 = this.wrapping_add(off!(classMEMCARD, mRetry));
                                    {
                                        let __a = __t14;
                                        let __v = ((m.r_u8(__t14) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                break 's1;
                            }
                            m.w_i32(pMc.wrapping_add(off!(MCD_INFO, r_no)), 0i32);
                            m.w_u8(this.wrapping_add(off!(classMEMCARD, mBusy)), 0u8);
                            return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
                        }
                    }
                }
            }
            break 's0;
        }
    }
    return 1i32;
}

pub(super) fn run_1388a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_info_1388a0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, format) == 0x14);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, r_no) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, type_) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mBusy) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classMEMCARD, mRetry) == 0x0);
};

/// `classMEMCARD::mcd_sys_check` at `0x138a30` (160 bytes), from `c_memcd/138a30_mcd_sys_check.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_check_138a30(g: &mut dyn Guest, this: u32, port: i32, slot: i32) -> i32 {
    let mut m = Mem::new(g);
    mcd_sys_check_138a30_body(&mut m, this, port, slot)
}

fn mcd_sys_check_138a30_body(m: &mut Mem<'_>, this: u32, mut port: i32, mut slot: i32) -> i32 {
    let mut pMc: u32 = 0u32;
    pMc = (this.wrapping_add(0x220 /* classMEMCARD::mMc */))
        .wrapping_add((port as u32).wrapping_mul(0x74));
    if ((m.r_i8(pMc.wrapping_add(off!(MCD_INFO, polling_busy))) as i32) == 0i32) {
        if ({
            let __t1: i32 = port;
            let __t2: i32 = slot;
            let __t3: u32 = pMc.wrapping_add(off!(MCD_INFO, type_));
            let __t4: u32 = 0x0u32;
            let __t5: u32 = 0x0u32;
            (m.call(
                0x121d78,
                &[
                    __t1 as i64 as u64,
                    __t2 as i64 as u64,
                    rt::sx(__t3),
                    rt::sx(__t4),
                    rt::sx(__t5),
                ],
                &[],
            )
            .0 as i32)
        } != 0i32)
        {
            return 1i32;
        }
        m.w_i8(pMc.wrapping_add(off!(MCD_INFO, polling_busy)), 1i8);
    }
    if ({
        let __t6: i32 = 1i32;
        let __t7: u32 = pMc.wrapping_add(off!(MCD_INFO, cmd));
        let __t8: u32 = pMc.wrapping_add(off!(MCD_INFO, result));
        (m.call(
            0x121c58,
            &[__t6 as i64 as u64, rt::sx(__t7), rt::sx(__t8)],
            &[],
        )
        .0 as i32)
    } == 0i32)
    {
        return 1i32;
    }
    m.w_i8(pMc.wrapping_add(off!(MCD_INFO, polling_busy)), 0i8);
    return m.r_i32(pMc.wrapping_add(off!(MCD_INFO, result)));
}

pub(super) fn run_138a30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(mcd_sys_check_138a30_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, cmd) == 0x4);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, polling_busy) == 0x70);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, result) == 0x10);
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, type_) == 0x8);
};

/// `classMEMCARD::mcd_sys_init` at `0x138ad0` (464 bytes), from `c_memcd/138ad0_mcd_sys_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mcd_sys_init_138ad0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    mcd_sys_init_138ad0_body(&mut m, this)
}

fn mcd_sys_init_138ad0_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    let mut ret: i32 = 0i32;
    let mut i_2: i32 = 0i32;
    let mut p: u32 = 0u32;
    let mut j: i32 = 0i32;
    ret = (m.call(0x121208, &[], &[]).0 as i32);
    if (ret != 0) {
        's0: {
            match ret {
                -101i32 => {
                    i_2 = 0i32;
                    'l1: loop {
                        m.step();
                        if !(i_2 < 5i32) {
                            break;
                        }
                        if !((m.call(0x121208, &[], &[]).0 as i32) != 0) {
                            break 'l1;
                        }
                        let _ = {
                            let __t1: u32 = 0x498bf0u32;
                            let __t2: i32 = i_2;
                            (m.call(0x126f60, &[rt::sx(__t1), __t2 as i64 as u64], &[]).0 as i32)
                        };
                        i_2 = i_2.wrapping_add(1i32);
                    }
                    break 's0;
                }
                -120i32 => {
                    let _ = {
                        let __t3: u32 = 0x498c10u32;
                        (m.call(0x126f60, &[rt::sx(__t3)], &[]).0 as i32)
                    };
                }
                -121i32 => {
                    let _ = {
                        let __t4: u32 = 0x498c30u32;
                        (m.call(0x126f60, &[rt::sx(__t4)], &[]).0 as i32)
                    };
                }
                _ => {}
            }
        }
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 2i32) {
            break;
        }
        p = (this.wrapping_add(0x220 /* classMEMCARD::mSlot */))
            .wrapping_add((i as u32).wrapping_mul(0x74));
        j = 0i32;
        'l1: loop {
            m.step();
            if !((j as u32) < 0x74u32) {
                break;
            }
            m.w_u8(
                {
                    let __t5: u32 = p;
                    p = p.wrapping_add(1);
                    __t5
                },
                0u8,
            );
            j = j.wrapping_add(1i32);
        }
        i = i.wrapping_add(1i32);
    }
    let _ = {
        let __t6: u32 = (this.wrapping_add(0x220 /* classMEMCARD::mSlot */))
            .wrapping_add(0x18 /* MCD_SLOT::mPath */);
        let __t7: u32 = 0x498c50u32;
        (m.call(0x127870, &[rt::sx(__t6), rt::sx(__t7)], &[]).0 as u32)
    };
    let _ = {
        let __t8: u32 = (this.wrapping_add(0x220 /* classMEMCARD::mSlot */))
            .wrapping_add(0x18 /* MCD_SLOT::mPath */);
        let __t9: u32 = 0x498bd0u32;
        (m.call(0x127468, &[rt::sx(__t8), rt::sx(__t9)], &[]).0 as u32)
    };
    let _ = {
        let __t10: u32 = (this.wrapping_add(0x220 /* classMEMCARD::mSlot */))
            .wrapping_add(0x18 /* MCD_SLOT::mPath */);
        let __t11: u32 = 0x498c50u32;
        (m.call(0x127468, &[rt::sx(__t10), rt::sx(__t11)], &[]).0 as u32)
    };
    let _ = {
        let __t12: u32 = ((this.wrapping_add(0x220 /* classMEMCARD::mSlot */)).wrapping_add(0x74))
            .wrapping_add(0x18 /* MCD_SLOT::mPath */);
        let __t13: u32 = 0x498c50u32;
        (m.call(0x127870, &[rt::sx(__t12), rt::sx(__t13)], &[]).0 as u32)
    };
    let _ = {
        let __t14: u32 = ((this.wrapping_add(0x220 /* classMEMCARD::mSlot */)).wrapping_add(0x74))
            .wrapping_add(0x18 /* MCD_SLOT::mPath */);
        let __t15: u32 = 0x498bd0u32;
        (m.call(0x127468, &[rt::sx(__t14), rt::sx(__t15)], &[]).0 as u32)
    };
    let _ = {
        let __t16: u32 = ((this.wrapping_add(0x220 /* classMEMCARD::mSlot */)).wrapping_add(0x74))
            .wrapping_add(0x18 /* MCD_SLOT::mPath */);
        let __t17: u32 = 0x498c50u32;
        (m.call(0x127468, &[rt::sx(__t16), rt::sx(__t17)], &[]).0 as u32)
    };
    m.w_u32(
        (this.wrapping_add(0x220 /* classMEMCARD::mSlot */))
            .wrapping_add(0x58 /* MCD_SLOT::mpBuff */),
        0x4be8c0u32,
    );
    m.w_u32(
        ((this.wrapping_add(0x220 /* classMEMCARD::mSlot */)).wrapping_add(0x74))
            .wrapping_add(0x58 /* MCD_SLOT::mpBuff */),
        0x4bf0c0u32,
    );
    m.w_i32(
        (this.wrapping_add(0x220 /* classMEMCARD::mSlot */))
            .wrapping_add(0x5c /* MCD_SLOT::mFile_no */),
        (-1i32),
    );
    m.w_i32(
        ((this.wrapping_add(0x220 /* classMEMCARD::mSlot */)).wrapping_add(0x74))
            .wrapping_add(0x5c /* MCD_SLOT::mFile_no */),
        (-1i32),
    );
}

pub(super) fn run_138ad0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        mcd_sys_init_138ad0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}
