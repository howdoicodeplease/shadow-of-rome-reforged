//! Draft translations of `c_savedata` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classCONFIGDATA::config_update` at `0x2f2520` (432 bytes), from `c_savedata/2f2520_config_update.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn config_update_2f2520(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    config_update_2f2520_body(&mut m, this)
}

fn config_update_2f2520_body(m: &mut Mem<'_>, this: u32) {
    let mut x: i32 = 0i32;
    let mut y: i32 = 0i32;
    if (m.r_u8(this.wrapping_add(0xc /* classCONFIGDATA::mc */)) != 0) {
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xffdfffffu32);
            m.w_u32(__a, __v);
        }
    } else {
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) | 0x200000u32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t1: u32 = 0x555680u32;
        let __t2: u8 = (rt::div_s32((m.r_u8(0x551409u32) as i32).wrapping_mul(90i32), 10i32) as u8);
        {
            let _ = m.call(0x2f7460, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x555680u32;
        let __t4: u16 = (m.r_u8(this.wrapping_add(8 /* classCONFIGDATA::m8 */)) as u16);
        {
            let _ = m.call(0x2f73f0, &[rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    {
        let __t5: u32 = 0x504cc0u32;
        let __t6: i32 = ({
            let __a = 0x4668c0u32
                .wrapping_add((m.r_u8(this.wrapping_add(0xa /* classCONFIGDATA::ma */)) as u32));
            m.r_u8(__a)
        } as i32);
        let __t7: i32 = (-1i32);
        let __t8: i32 = (-1i32);
        {
            let _ = m.call(
                0x229890,
                &[
                    rt::sx(__t5),
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t9: u32 = 0x504cc0u32;
        let __t10: u32 = (m.r_u8(this.wrapping_add(8 /* classCONFIGDATA::m8 */)) as u32);
        {
            let _ = m.call(0x229820, &[rt::sx(__t9), rt::sx(__t10)], &[]);
        }
    };
    y = (m.r_i8(this.wrapping_add(6 /* classCONFIGDATA::m6 */)) as i32);
    x = (m.r_i8(this.wrapping_add(5 /* classCONFIGDATA::m5 */)) as i32);
    if ((m.r_u8(this.wrapping_add(2 /* classCONFIGDATA::m2 */)) as i32) == 2i32) {
        {
            let __a = 0x4ec820u32;
            let __v = {
                m.w_u64(
                    0x4ec858u32,
                    ((((y.wrapping_add(72i32) as u64).wrapping_shl(12u32)
                        | ((x.wrapping_mul(5i32)).wrapping_add(0x27ci32) as u64))
                        | 0x1fd9ff00000000u64)
                        | 0x2000000u64),
                );
                let __t11: u64 = m.r_u64(0x4ec858u32);
                __t11
            };
            m.w_u64(__a, __v);
        }
    } else {
        {
            let __a = 0x4ec820u32;
            let __v = {
                m.w_u64(
                    0x4ec858u32,
                    ((((y.wrapping_add(50i32) as u64).wrapping_shl(12u32)
                        | ((x.wrapping_mul(5i32)).wrapping_add(0x27ci32) as u64))
                        | 0x1bf9ff00000000u64)
                        | 0x2000000u64),
                );
                let __t12: u64 = m.r_u64(0x4ec858u32);
                __t12
            };
            m.w_u64(__a, __v);
        }
    }
}

pub(super) fn run_2f2520(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        config_update_2f2520_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classCONFIGDATA::config_reset` at `0x2f26d0` (600 bytes), from `c_savedata/2f26d0_config_reset.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn config_reset_2f26d0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    config_reset_2f26d0_body(&mut m, this)
}

fn config_reset_2f26d0_body(m: &mut Mem<'_>, this: u32) {
    m.w_i8(this.wrapping_add(6 /* classCONFIGDATA::m6 */), 0i8);
    m.w_i8(this.wrapping_add(5 /* classCONFIGDATA::m5 */), 0i8);
    m.w_u8(this.wrapping_add(7 /* classCONFIGDATA::m7 */), 1u8);
    m.w_u8(this.wrapping_add(8 /* classCONFIGDATA::m8 */), 1u8);
    m.w_u8(this.wrapping_add(9 /* classCONFIGDATA::m9 */), 10u8);
    m.w_u8(this.wrapping_add(0xa /* classCONFIGDATA::ma */), 10u8);
    m.w_u8(this.wrapping_add(0xb /* classCONFIGDATA::mb */), 10u8);
    m.w_u8(this.wrapping_add(0xc /* classCONFIGDATA::mc */), 1u8);
    m.w_u8(this.wrapping_add(0xd /* classCONFIGDATA::md */), 0u8);
    m.w_u8(this.wrapping_add(0xe /* classCONFIGDATA::me */), 0u8);
    if ((m.r_u8(this.wrapping_add(1 /* classCONFIGDATA::m1 */)) as i32) == 1i32) {
        m.w_u8(this.wrapping_add(0x11 /* classCONFIGDATA::m11 */), 3u8);
        m.w_u8(this.wrapping_add(0x10 /* classCONFIGDATA::m10 */), 1u8);
    } else {
        m.w_u8(this.wrapping_add(0x11 /* classCONFIGDATA::m11 */), 1u8);
        m.w_u8(this.wrapping_add(0x10 /* classCONFIGDATA::m10 */), 0u8);
    }
    m.w_u8(this.wrapping_add(0x12 /* classCONFIGDATA::m12 */), 1u8);
    's0: {
        match (m.r_u8(this.wrapping_add(1 /* classCONFIGDATA::m1 */)) as i32) {
            2i32 => {
                m.w_u8(this.wrapping_add(3 /* classCONFIGDATA::m3 */), 80u8);
            }
            3i32 => {
                m.w_u8(this.wrapping_add(3 /* classCONFIGDATA::m3 */), 80u8);
            }
            _ => {
                m.w_u8(this.wrapping_add(3 /* classCONFIGDATA::m3 */), 26u8);
            }
        }
    }
    {
        let __t1: u32 = this;
        config_reset_2f26d0__configdata_config_update(m, __t1)
    };
}

fn config_reset_2f26d0__configdata_config_update(m: &mut Mem<'_>, this: u32) {
    let mut x: i32 = 0i32;
    let mut y: i32 = 0i32;
    if (m.r_u8(this.wrapping_add(0xc /* classCONFIGDATA::mc */)) != 0) {
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xffdfffffu32);
            m.w_u32(__a, __v);
        }
    } else {
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) | 0x200000u32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t1: u32 = 0x555680u32;
        let __t2: u8 = (rt::div_s32((m.r_u8(0x551409u32) as i32).wrapping_mul(90i32), 10i32) as u8);
        {
            let _ = m.call(0x2f7460, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x555680u32;
        let __t4: u16 = (m.r_u8(this.wrapping_add(8 /* classCONFIGDATA::m8 */)) as u16);
        {
            let _ = m.call(0x2f73f0, &[rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    {
        let __t5: u32 = 0x504cc0u32;
        let __t6: i32 = ({
            let __a = 0x4668c0u32
                .wrapping_add((m.r_u8(this.wrapping_add(0xa /* classCONFIGDATA::ma */)) as u32));
            m.r_u8(__a)
        } as i32);
        let __t7: i32 = (-1i32);
        let __t8: i32 = (-1i32);
        {
            let _ = m.call(
                0x229890,
                &[
                    rt::sx(__t5),
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t9: u32 = 0x504cc0u32;
        let __t10: u32 = (m.r_u8(this.wrapping_add(8 /* classCONFIGDATA::m8 */)) as u32);
        {
            let _ = m.call(0x229820, &[rt::sx(__t9), rt::sx(__t10)], &[]);
        }
    };
    y = (m.r_i8(this.wrapping_add(6 /* classCONFIGDATA::m6 */)) as i32);
    x = (m.r_i8(this.wrapping_add(5 /* classCONFIGDATA::m5 */)) as i32);
    if ((m.r_u8(this.wrapping_add(2 /* classCONFIGDATA::m2 */)) as i32) == 2i32) {
        {
            let __a = 0x4ec820u32;
            let __v = {
                m.w_u64(
                    0x4ec858u32,
                    ((((y.wrapping_add(72i32) as u64).wrapping_shl(12u32)
                        | ((x.wrapping_mul(5i32)).wrapping_add(0x27ci32) as u64))
                        | 0x1fd9ff00000000u64)
                        | 0x2000000u64),
                );
                let __t11: u64 = m.r_u64(0x4ec858u32);
                __t11
            };
            m.w_u64(__a, __v);
        }
    } else {
        {
            let __a = 0x4ec820u32;
            let __v = {
                m.w_u64(
                    0x4ec858u32,
                    ((((y.wrapping_add(50i32) as u64).wrapping_shl(12u32)
                        | ((x.wrapping_mul(5i32)).wrapping_add(0x27ci32) as u64))
                        | 0x1bf9ff00000000u64)
                        | 0x2000000u64),
                );
                let __t12: u64 = m.r_u64(0x4ec858u32);
                __t12
            };
            m.w_u64(__a, __v);
        }
    }
}

pub(super) fn run_2f26d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        config_reset_2f26d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}
