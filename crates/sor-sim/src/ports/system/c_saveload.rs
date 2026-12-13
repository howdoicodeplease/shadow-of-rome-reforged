//! Draft translations of `c_saveload` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `SAVELOAD_SYSTEM` assignment as the retail code does it, member by
/// member: 0x800 bytes of words, three bytes, a 23-byte array, then two
/// words at 0x81c. The two padding bytes at 0x81a are not copied.
fn copy_saveload_system(m: &mut Mem<'_>, dst: u32, src: u32) {
    m.copy(dst, src, 0x81a);
    m.copy(dst.wrapping_add(0x81c), src.wrapping_add(0x81c), 8);
}

/// `classSAVELOAD::save_user_file` at `0x33dbd0` (1224 bytes), from `c_saveload/33dbd0_save_user_file.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn save_user_file_33dbd0(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    save_user_file_33dbd0_body(&mut m, this)
}

fn save_user_file_33dbd0_body(m: &mut Mem<'_>, this: u32) -> i32 {
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno3))) as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            4i32 => 4,
            5i32 => 5,
            6i32 => 6,
            7i32 => 7,
            8i32 => 8,
            _ => 9,
        };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_i16(0x4be5b0u32.wrapping_add(2 /* classMEMCARD::mMode */), 2i16);
            let _ = {
                let __t2: u32 = 0x4be5b0u32.wrapping_add(0x20 /* classMEMCARD::mName */);
                let __t3: u32 = 0x4a1330u32;
                (m.call(0x127870, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as u32)
            };
            let _ = {
                let __t4: u32 = 0x55c360u32;
                let __t5: u32 = 0x551c00u32;
                let __t6: u32 = 0x1360u32;
                (m.call(0x125ba0, &[rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[])
                    .0 as u32)
            };
            {
                let __a = 0x55c360u32.wrapping_add(0xcc0 /* SAVELOAD_USER::mArea */);
                let __v = m.r_u8(0x4be304u32);
                m.w_u8(__a, __v);
            }
            {
                let __a = 0x55c360u32.wrapping_add(0xa58 /* SAVELOAD_USER::mPlay_time */);
                let __v = m.r_u32(0x4be314u32);
                m.w_u32(__a, __v);
            }
            {
                let __a = 0x55c360u32.wrapping_add(0x1378 /* SAVELOAD_USER::mSum */);
                let __v = {
                    let __t7: u32 = 0x55c360u32;
                    let __t8: u32 = 0x1378u32;
                    save_user_file_33dbd0__calc_sum(m, __t7, __t8)
                };
                m.w_u32(__a, __v);
            }
            {
                let __a = 0x55c360u32.wrapping_add(0x137c /* SAVELOAD_USER::mXor */);
                let __v = {
                    let __t9: u32 = 0x55c360u32;
                    let __t10: u32 = 0x4deu32;
                    save_user_file_33dbd0__calc_xor(m, __t9, __t10)
                };
                m.w_u32(__a, __v);
            }
            {
                let __a = 0x55c160u32.wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as u32).wrapping_mul(0x30)) /* SAVELOAD_INDEX_FILE::mUsed */;
                let __v = 1u8;
                m.w_u8(__a, __v);
            }
            {
                let __t11: u32 = this;
                let __t12: i8 = m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)));
                {
                    let _ = m.call(0x33d380, &[rt::sx(__t11), __t12 as i64 as u64], &[]);
                }
            };
            {
                let __t13: u32 = this;
                {
                    let _ = m.call(0x33d620, &[rt::sx(__t13)], &[]);
                }
            };
        }
        if __entry <= 1 {
            if (!({
                let __t14: u32 = 0x4be5b0u32;
                let __t15: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t16: i32 = 0i32;
                (m.call(
                    0x138550,
                    &[rt::sx(__t14), __t15 as i64 as u64, __t16 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
                && ({
                    let __t17: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t17)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t18 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t18;
                        let __v = ((m.r_u8(__t18) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __a = 0x4be5b0u32.wrapping_add(4 /* classMEMCARD::mSeek_pos */);
                    let __v = ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                        .wrapping_mul(0x1380i32))
                    .wrapping_add(0x824i32);
                    m.w_i32(__a, __v);
                }
                m.w_i32(
                    0x4be5b0u32.wrapping_add(8 /* classMEMCARD::mSeek_mode */),
                    0i32,
                );
            }
            break 's0;
        }
        if __entry <= 2 {
            if (!({
                let __t19: u32 = 0x4be5b0u32;
                let __t20: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t21: i32 = 0i32;
                (m.call(
                    0x138260,
                    &[rt::sx(__t19), __t20 as i64 as u64, __t21 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
                && ({
                    let __t22: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t22)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t23 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t23;
                        let __v = ((m.r_u8(__t23) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55c360u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x1380i32,
                );
            }
            break 's0;
        }
        if __entry <= 3 {
            if (!({
                let __t24: u32 = 0x4be5b0u32;
                let __t25: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t26: i32 = 0i32;
                (m.call(
                    0x137f30,
                    &[rt::sx(__t24), __t25 as i64 as u64, __t26 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
                && ({
                    let __t27: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t27)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t28 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t28;
                        let __v = ((m.r_u8(__t28) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i32(
                    0x4be5b0u32.wrapping_add(4 /* classMEMCARD::mSeek_pos */),
                    0i32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(8 /* classMEMCARD::mSeek_mode */),
                    0i32,
                );
            }
            break 's0;
        }
        if __entry <= 4 {
            if (!({
                let __t29: u32 = 0x4be5b0u32;
                let __t30: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t31: i32 = 0i32;
                (m.call(
                    0x138260,
                    &[rt::sx(__t29), __t30 as i64 as u64, __t31 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
                && ({
                    let __t32: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t32)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t33 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t33;
                        let __v = ((m.r_u8(__t33) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55b930u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x824i32,
                );
            }
            break 's0;
        }
        if __entry <= 5 {
            if (!({
                let __t34: u32 = 0x4be5b0u32;
                let __t35: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t36: i32 = 0i32;
                (m.call(
                    0x137f30,
                    &[rt::sx(__t34), __t35 as i64 as u64, __t36 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
                && ({
                    let __t37: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t37)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t38 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t38;
                        let __v = ((m.r_u8(__t38) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i32(
                    0x4be5b0u32.wrapping_add(4 /* classMEMCARD::mSeek_pos */),
                    0xcb24i32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(8 /* classMEMCARD::mSeek_mode */),
                    0i32,
                );
            }
            break 's0;
        }
        if __entry <= 6 {
            if (!({
                let __t39: u32 = 0x4be5b0u32;
                let __t40: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t41: i32 = 0i32;
                (m.call(
                    0x138260,
                    &[rt::sx(__t39), __t40 as i64 as u64, __t41 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
                && ({
                    let __t42: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t42)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t43 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t43;
                        let __v = ((m.r_u8(__t43) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55c160u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x200i32,
                );
            }
            break 's0;
        }
        if __entry <= 7 {
            if (!({
                let __t44: u32 = 0x4be5b0u32;
                let __t45: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t46: i32 = 0i32;
                (m.call(
                    0x137f30,
                    &[rt::sx(__t44), __t45 as i64 as u64, __t46 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } != 0)
                && ({
                    let __t47: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t47)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t48 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t48;
                        let __v = ((m.r_u8(__t48) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 8 {
            if (({
                let __t49: u32 = 0x4be5b0u32;
                let __t50: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t51: i32 = 0i32;
                (m.call(
                    0x1383e0,
                    &[rt::sx(__t49), __t50 as i64 as u64, __t51 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
                && ({
                    let __t52: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t52)], &[]).0 as i32)
                } >= 0i32))
            {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                {
                    let __a = 0x4ea168u32;
                    let __v = (m.r_u32(0x4ea168u32) | 128u32);
                    m.w_u32(__a, __v);
                }
                return 1i32;
            }
            break 's0;
        }
    }
    return 0i32;
}

fn save_user_file_33dbd0__calc_xor(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = (sum
            ^ m.r_u32({
                let __t1: u32 = p;
                p = p.wrapping_add(4);
                __t1
            }));
        i = i.wrapping_add(1i32);
    }
    return sum;
}

fn save_user_file_33dbd0__calc_sum(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = sum.wrapping_add(
            (m.r_u8({
                let __t1: u32 = p;
                p = p.wrapping_add(1);
                __t1
            }) as u32),
        );
        i = i.wrapping_add(1i32);
    }
    return sum;
}

pub(super) fn run_33dbd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            save_user_file_33dbd0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::save_system_file` at `0x33e0a0` (440 bytes), from `c_saveload/33e0a0_save_system_file.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn save_system_file_33e0a0(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    save_system_file_33e0a0_body(&mut m, this)
}

fn save_system_file_33e0a0_body(m: &mut Mem<'_>, this: u32) -> i32 {
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno3))) as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            4i32 => 4,
            _ => 5,
        };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_i16(0x4be5b0u32.wrapping_add(2 /* classMEMCARD::mMode */), 2i16);
            let _ = {
                let __t2: u32 = 0x4be5b0u32.wrapping_add(0x20 /* classMEMCARD::mName */);
                let __t3: u32 = 0x4a1330u32;
                (m.call(0x127870, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as u32)
            };
        }
        if __entry <= 1 {
            if (({
                let __t4: u32 = 0x4be5b0u32;
                let __t5: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t6: i32 = 0i32;
                (m.call(
                    0x138550,
                    &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t7: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t7)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t8 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t8;
                        let __v = ((m.r_u8(__t8) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i32(0x4be5b0u32.wrapping_add(4 /* classMEMCARD::m4 */), 0i32);
                m.w_i32(0x4be5b0u32.wrapping_add(8 /* classMEMCARD::m8 */), 0i32);
            }
            break 's0;
        }
        if __entry <= 2 {
            if (({
                let __t9: u32 = 0x4be5b0u32;
                let __t10: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t11: i32 = 0i32;
                (m.call(
                    0x138260,
                    &[rt::sx(__t9), __t10 as i64 as u64, __t11 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t12: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t12)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t13 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t13;
                        let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __a = this.wrapping_add(8 /* classSAVELOAD::m8 */);
                    let __v = m.r_i8(this.wrapping_add(0x886 /* classSAVELOAD::m886 */));
                    m.w_i8(__a, __v);
                }
                {
                    let __t14: u32 = this;
                    {
                        let _ = m.call(0x33d620, &[rt::sx(__t14)], &[]);
                    }
                };
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55b930u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x824i32,
                );
            }
            break 's0;
        }
        if __entry <= 3 {
            if (({
                let __t15: u32 = 0x4be5b0u32;
                let __t16: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t17: i32 = 0i32;
                (m.call(
                    0x137f30,
                    &[rt::sx(__t15), __t16 as i64 as u64, __t17 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t18: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t18)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t19 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t19;
                        let __v = ((m.r_u8(__t19) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 4 {
            if (({
                let __t20: u32 = 0x4be5b0u32;
                let __t21: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t22: i32 = 0i32;
                (m.call(
                    0x1383e0,
                    &[rt::sx(__t20), __t21 as i64 as u64, __t22 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
                && ({
                    let __t23: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t23)], &[]).0 as i32)
                } >= 0i32))
            {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                return 1i32;
            }
            break 's0;
        }
    }
    return 0i32;
}

pub(super) fn run_33e0a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(save_system_file_33e0a0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
};

/// `classSAVELOAD::load_user_file` at `0x33e260` (896 bytes), from `c_saveload/33e260_load_user_file.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn load_user_file_33e260(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    load_user_file_33e260_body(&mut m, this)
}

fn load_user_file_33e260_body(m: &mut Mem<'_>, this: u32) -> i32 {
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno3))) as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            4i32 => 4,
            _ => 5,
        };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_i16(0x4be5b0u32.wrapping_add(2 /* classMEMCARD::mMode */), 1i16);
            let _ = {
                let __t2: u32 = 0x4be5b0u32.wrapping_add(0x20 /* classMEMCARD::mName */);
                let __t3: u32 = 0x4a1330u32;
                (m.call(0x127870, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as u32)
            };
        }
        if __entry <= 1 {
            if (({
                let __t4: u32 = 0x4be5b0u32;
                let __t5: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t6: i32 = 0i32;
                (m.call(
                    0x138550,
                    &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t7: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t7)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t8 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t8;
                        let __v = ((m.r_u8(__t8) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __a = 0x4be5b0u32.wrapping_add(4 /* classMEMCARD::m4 */);
                    let __v = ((m.r_i8(this.wrapping_add(8 /* classSAVELOAD::m8 */)) as i32)
                        .wrapping_mul(0x1380i32))
                    .wrapping_add(0x824i32);
                    m.w_i32(__a, __v);
                }
                m.w_i32(0x4be5b0u32.wrapping_add(8 /* classMEMCARD::m8 */), 0i32);
            }
            break 's0;
        }
        if __entry <= 2 {
            if (({
                let __t9: u32 = 0x4be5b0u32;
                let __t10: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t11: i32 = 0i32;
                (m.call(
                    0x138260,
                    &[rt::sx(__t9), __t10 as i64 as u64, __t11 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t12: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t12)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t13 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t13;
                        let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55c360u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x1380i32,
                );
            }
            break 's0;
        }
        if __entry <= 3 {
            if (({
                let __t14: u32 = 0x4be5b0u32;
                let __t15: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t16: i32 = 0i32;
                (m.call(
                    0x1380d0,
                    &[rt::sx(__t14), __t15 as i64 as u64, __t16 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t17: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t17)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t18 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t18;
                        let __v = ((m.r_u8(__t18) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 4 {
            if (({
                let __t19: u32 = 0x4be5b0u32;
                let __t20: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t21: i32 = 0i32;
                (m.call(
                    0x1383e0,
                    &[rt::sx(__t19), __t20 as i64 as u64, __t21 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
                && ({
                    let __t22: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t22)], &[]).0 as i32)
                } >= 0i32))
            {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                if (m.r_u32(0x55c360u32.wrapping_add(0x1378 /* SVLD_USER_DATA::mSum */)) != {
                    let __t23: u32 = 0x55c360u32;
                    let __t24: u32 = 0x1378u32;
                    load_user_file_33e260__calc_sum(m, __t23, __t24)
                }) {
                    m.w_u8(this.wrapping_add(4 /* classSAVELOAD::mRno4 */), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(0xa /* classSAVELOAD::mA */), 1u8);
                    m.w_i16(this.wrapping_add(0x14 /* classSAVELOAD::m14 */), 5i16);
                    return 0i32;
                }
                if (m.r_u32(0x55c360u32.wrapping_add(0x137c /* SVLD_USER_DATA::mXor */)) != {
                    let __t25: u32 = 0x55c360u32;
                    let __t26: u32 = 0x4deu32;
                    load_user_file_33e260__calc_xor(m, __t25, __t26)
                }) {
                    m.w_u8(this.wrapping_add(4 /* classSAVELOAD::mRno4 */), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(0xa /* classSAVELOAD::mA */), 1u8);
                    m.w_i16(this.wrapping_add(0x14 /* classSAVELOAD::m14 */), 5i16);
                    return 0i32;
                }
                {
                    let __a = 0x4ea168u32;
                    let __v = (m.r_u32(0x4ea168u32) | 128u32);
                    m.w_u32(__a, __v);
                }
                return 1i32;
            }
            break 's0;
        }
    }
    return 0i32;
}

fn load_user_file_33e260__calc_xor(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = (sum
            ^ m.r_u32({
                let __t1: u32 = p;
                p = p.wrapping_add(4);
                __t1
            }));
        i = i.wrapping_add(1i32);
    }
    return sum;
}

fn load_user_file_33e260__calc_sum(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = sum.wrapping_add(
            (m.r_u8({
                let __t1: u32 = p;
                p = p.wrapping_add(1);
                __t1
            }) as u32),
        );
        i = i.wrapping_add(1i32);
    }
    return sum;
}

pub(super) fn run_33e260(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            load_user_file_33e260_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
};

/// `classSAVELOAD::load_index_file` at `0x33e5e0` (848 bytes), from `c_saveload/33e5e0_load_index_file.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn load_index_file_33e5e0(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    load_index_file_33e5e0_body(&mut m, this)
}

fn load_index_file_33e5e0_body(m: &mut Mem<'_>, this: u32) -> i32 {
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno3))) as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            4i32 => 4,
            _ => 5,
        };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_i16(0x4be5b0u32.wrapping_add(2 /* classMEMCARD::mMode */), 1i16);
            let _ = {
                let __t2: u32 = 0x4be5b0u32.wrapping_add(0x20 /* classMEMCARD::mName */);
                let __t3: u32 = 0x4a1330u32;
                (m.call(0x127870, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as u32)
            };
        }
        if __entry <= 1 {
            if (({
                let __t4: u32 = 0x4be5b0u32;
                let __t5: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t6: i32 = 0i32;
                (m.call(
                    0x138550,
                    &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t7: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t7)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t8 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t8;
                        let __v = ((m.r_u8(__t8) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i32(
                    0x4be5b0u32.wrapping_add(4 /* classMEMCARD::m4 */),
                    0xcb24i32,
                );
                m.w_i32(0x4be5b0u32.wrapping_add(8 /* classMEMCARD::m8 */), 0i32);
            }
            break 's0;
        }
        if __entry <= 2 {
            if (({
                let __t9: u32 = 0x4be5b0u32;
                let __t10: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t11: i32 = 0i32;
                (m.call(
                    0x138260,
                    &[rt::sx(__t9), __t10 as i64 as u64, __t11 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t12: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t12)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t13 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t13;
                        let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55c160u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x200i32,
                );
            }
            break 's0;
        }
        if __entry <= 3 {
            if (({
                let __t14: u32 = 0x4be5b0u32;
                let __t15: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t16: i32 = 0i32;
                (m.call(
                    0x1380d0,
                    &[rt::sx(__t14), __t15 as i64 as u64, __t16 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t17: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t17)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t18 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t18;
                        let __v = ((m.r_u8(__t18) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 4 {
            if (({
                let __t19: u32 = 0x4be5b0u32;
                let __t20: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t21: i32 = 0i32;
                (m.call(
                    0x1383e0,
                    &[rt::sx(__t19), __t20 as i64 as u64, __t21 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
                && ({
                    let __t22: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t22)], &[]).0 as i32)
                } >= 0i32))
            {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                if (m.r_u32(0x55c160u32.wrapping_add(0x1f8 /* SVLD_INDEX_DATA::mSum */)) != {
                    let __t23: u32 = 0x55c160u32;
                    let __t24: u32 = 0x1f8u32;
                    load_index_file_33e5e0__calc_sum(m, __t23, __t24)
                }) {
                    m.w_u8(this.wrapping_add(4 /* classSAVELOAD::mRno4 */), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(0xa /* classSAVELOAD::mA */), 1u8);
                    m.w_i16(this.wrapping_add(0x14 /* classSAVELOAD::m14 */), 5i16);
                    return 0i32;
                }
                if (m.r_u32(0x55c160u32.wrapping_add(0x1fc /* SVLD_INDEX_DATA::mXor */)) != {
                    let __t25: u32 = 0x55c160u32;
                    let __t26: u32 = 126u32;
                    load_index_file_33e5e0__calc_xor(m, __t25, __t26)
                }) {
                    m.w_u8(this.wrapping_add(4 /* classSAVELOAD::mRno4 */), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(0xa /* classSAVELOAD::mA */), 1u8);
                    m.w_i16(this.wrapping_add(0x14 /* classSAVELOAD::m14 */), 5i16);
                    return 0i32;
                }
                return 1i32;
            }
            break 's0;
        }
    }
    return 0i32;
}

fn load_index_file_33e5e0__calc_xor(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = (sum
            ^ m.r_u32({
                let __t1: u32 = p;
                p = p.wrapping_add(4);
                __t1
            }));
        i = i.wrapping_add(1i32);
    }
    return sum;
}

fn load_index_file_33e5e0__calc_sum(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = sum.wrapping_add(
            (m.r_u8({
                let __t1: u32 = p;
                p = p.wrapping_add(1);
                __t1
            }) as u32),
        );
        i = i.wrapping_add(1i32);
    }
    return sum;
}

pub(super) fn run_33e5e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(load_index_file_33e5e0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
};

/// `classSAVELOAD::load_system_file` at `0x33e930` (752 bytes), from `c_saveload/33e930_load_system_file.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn load_system_file_33e930(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    load_system_file_33e930_body(&mut m, this)
}

fn load_system_file_33e930_body(m: &mut Mem<'_>, this: u32) -> i32 {
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno3))) as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            _ => 4,
        };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_i16(0x4be5b0u32.wrapping_add(2 /* classMEMCARD::mMode */), 1i16);
            let _ = {
                let __t2: u32 = 0x4be5b0u32.wrapping_add(0x20 /* classMEMCARD::mName */);
                let __t3: u32 = 0x4a1330u32;
                (m.call(0x127870, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as u32)
            };
        }
        if __entry <= 1 {
            if (({
                let __t4: u32 = 0x4be5b0u32;
                let __t5: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t6: i32 = 0i32;
                (m.call(
                    0x138550,
                    &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t7: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t7)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t8 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t8;
                        let __v = ((m.r_u8(__t8) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55b930u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x824i32,
                );
            }
            break 's0;
        }
        if __entry <= 2 {
            if (({
                let __t9: u32 = 0x4be5b0u32;
                let __t10: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t11: i32 = 0i32;
                (m.call(
                    0x1380d0,
                    &[rt::sx(__t9), __t10 as i64 as u64, __t11 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } == 0i32)
                && ({
                    let __t12: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t12)], &[]).0 as i32)
                } >= 0i32))
            {
                {
                    let __t13 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t13;
                        let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 3 {
            if (({
                let __t14: u32 = 0x4be5b0u32;
                let __t15: i32 = (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                let __t16: i32 = 0i32;
                (m.call(
                    0x1383e0,
                    &[rt::sx(__t14), __t15 as i64 as u64, __t16 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
                && ({
                    let __t17: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t17)], &[]).0 as i32)
                } >= 0i32))
            {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                if (m.r_u32(0x55b930u32.wrapping_add(0x81c /* SVLD_SYSTEM_DATA::mSum */)) != {
                    let __t18: u32 = 0x55b930u32;
                    let __t19: u32 = 0x81cu32;
                    load_system_file_33e930__calc_sum(m, __t18, __t19)
                }) {
                    m.w_u8(this.wrapping_add(4 /* classSAVELOAD::mRno4 */), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(0xa /* classSAVELOAD::mA */), 1u8);
                    m.w_i16(this.wrapping_add(0x14 /* classSAVELOAD::m14 */), 5i16);
                    return 0i32;
                }
                if (m.r_u32(0x55b930u32.wrapping_add(0x820 /* SVLD_SYSTEM_DATA::mXor */)) != {
                    let __t20: u32 = 0x55b930u32;
                    let __t21: u32 = 0x207u32;
                    load_system_file_33e930__calc_xor(m, __t20, __t21)
                }) {
                    m.w_u8(this.wrapping_add(4 /* classSAVELOAD::mRno4 */), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(0xa /* classSAVELOAD::mA */), 1u8);
                    m.w_i16(this.wrapping_add(0x14 /* classSAVELOAD::m14 */), 5i16);
                    return 0i32;
                }
                return 1i32;
            }
            break 's0;
        }
    }
    return 0i32;
}

fn load_system_file_33e930__calc_xor(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = (sum
            ^ m.r_u32({
                let __t1: u32 = p;
                p = p.wrapping_add(4);
                __t1
            }));
        i = i.wrapping_add(1i32);
    }
    return sum;
}

fn load_system_file_33e930__calc_sum(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = sum.wrapping_add(
            (m.r_u8({
                let __t1: u32 = p;
                p = p.wrapping_add(1);
                __t1
            }) as u32),
        );
        i = i.wrapping_add(1i32);
    }
    return sum;
}

pub(super) fn run_33e930(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(load_system_file_33e930_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
};

/// `classSAVELOAD::create_save_file` at `0x33ec20` (1396 bytes), from `c_saveload/33ec20_create_save_file.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn create_save_file_33ec20(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    create_save_file_33ec20_body(&mut m, this)
}

fn create_save_file_33ec20_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut i: i32 = 0i32;
    let mut p: u32 = 0u32;
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno3))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i16(
                    0x4be5b0u32.wrapping_add(2 /* classMEMCARD::mMode */),
                    0x200i16,
                );
                let _ = {
                    let __t2: u32 = 0x4be5b0u32.wrapping_add(0x20 /* classMEMCARD::mName */);
                    let __t3: u32 = 0x4a1330u32;
                    (m.call(0x127870, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as u32)
                };
                p = 0x55b930u32;
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !((i as u32) < 0x824u32) {
                        break;
                    }
                    m.w_i8(
                        {
                            let __t4: u32 = p;
                            p = p.wrapping_add(1);
                            __t4
                        },
                        0i8,
                    );
                    i = i.wrapping_add(1i32);
                }
                p = 0x55c160u32;
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !((i as u32) < 0x200u32) {
                        break;
                    }
                    m.w_i8(
                        {
                            let __t5: u32 = p;
                            p = p.wrapping_add(1);
                            __t5
                        },
                        0i8,
                    );
                    i = i.wrapping_add(1i32);
                }
                p = 0x55c360u32;
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !((i as u32) < 0x1380u32) {
                        break;
                    }
                    m.w_i8(
                        {
                            let __t6: u32 = p;
                            p = p.wrapping_add(1);
                            __t6
                        },
                        0i8,
                    );
                    i = i.wrapping_add(1i32);
                }
            }
            1i32 => {
                if (!({
                    let __t7: u32 = 0x4be5b0u32;
                    let __t8: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t9: i32 = 0i32;
                    (m.call(
                        0x138550,
                        &[rt::sx(__t7), __t8 as i64 as u64, __t9 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                    && ({
                        let __t10: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t10)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t11 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                        {
                            let __a = __t11;
                            let __v = ((m.r_u8(__t11) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), (-1i8));
                    {
                        let __t12: u32 = this;
                        {
                            let _ = m.call(0x33d620, &[rt::sx(__t12)], &[]);
                        }
                    };
                    m.w_u32(
                        0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                        0x55b930u32,
                    );
                    m.w_i32(
                        0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                        0x824i32,
                    );
                }
            }
            2i32 => {
                if (!({
                    let __t13: u32 = 0x4be5b0u32;
                    let __t14: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t15: i32 = 0i32;
                    (m.call(
                        0x137f30,
                        &[rt::sx(__t13), __t14 as i64 as u64, __t15 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                    && ({
                        let __t16: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t16)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t17 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                        {
                            let __a = __t17;
                            let __v = ((m.r_u8(__t17) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                }
            }
            3i32 => {
                {
                    let __t18 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t18;
                        let __v = ((m.r_u8(__t18) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                let _ = {
                    let __t19: u32 = 0x55c360u32;
                    let __t20: u32 = 0x551c00u32;
                    let __t21: u32 = 0x1360u32;
                    (m.call(
                        0x125ba0,
                        &[rt::sx(__t19), rt::sx(__t20), rt::sx(__t21)],
                        &[],
                    )
                    .0 as u32)
                };
                {
                    let __a = 0x55c360u32.wrapping_add(0xcc0 /* SAVELOAD_USER::mArea */);
                    let __v = m.r_u8(0x4be304u32);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = 0x55c360u32.wrapping_add(0xa58 /* SAVELOAD_USER::mPlay_time */);
                    let __v = m.r_u32(0x4be314u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x55c360u32.wrapping_add(0x1378 /* SAVELOAD_USER::mSum */);
                    let __v = {
                        let __t22: u32 = 0x55c360u32;
                        let __t23: u32 = 0x1378u32;
                        create_save_file_33ec20__calc_sum(m, __t22, __t23)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x55c360u32.wrapping_add(0x137c /* SAVELOAD_USER::mXor */);
                    let __v = {
                        let __t24: u32 = 0x55c360u32;
                        let __t25: u32 = 0x4deu32;
                        create_save_file_33ec20__calc_xor(m, __t24, __t25)
                    };
                    m.w_u32(__a, __v);
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55c360u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x1380i32,
                );
            }
            4i32 => {
                if (!({
                    let __t26: u32 = 0x4be5b0u32;
                    let __t27: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t28: i32 = 0i32;
                    (m.call(
                        0x137f30,
                        &[rt::sx(__t26), __t27 as i64 as u64, __t28 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                    && ({
                        let __t29: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t29)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t30 = this.wrapping_add(off!(classSAVELOAD, mFile_no));
                        {
                            let __a = __t30;
                            let __v = ((m.r_i8(__t30) as i32).wrapping_add(1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32) < 10i32) {
                        {
                            let __t31 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                            {
                                let __a = __t31;
                                let __v = ((m.r_u8(__t31) as i32).wrapping_sub(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    } else {
                        {
                            let __t32 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                            {
                                let __a = __t32;
                                let __v = ((m.r_u8(__t32) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                    }
                }
            }
            5i32 => {
                {
                    let __t33 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t33;
                        let __v = ((m.r_u8(__t33) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !(i < 10i32) {
                        break;
                    }
                    {
                        let __t34: u32 = this;
                        let __t35: i8 = (i as i8);
                        {
                            let _ = m.call(0x33d380, &[rt::sx(__t34), __t35 as i64 as u64], &[]);
                        }
                    };
                    i = i.wrapping_add(1i32);
                }
                m.w_u32(
                    0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                    0x55c160u32,
                );
                m.w_i32(
                    0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                    0x200i32,
                );
            }
            6i32 => {
                if (!({
                    let __t36: u32 = 0x4be5b0u32;
                    let __t37: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t38: i32 = 0i32;
                    (m.call(
                        0x137f30,
                        &[rt::sx(__t36), __t37 as i64 as u64, __t38 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                    && ({
                        let __t39: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t39)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t40 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                        {
                            let __a = __t40;
                            let __v = ((m.r_u8(__t40) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                }
            }
            7i32 => {
                if (({
                    let __t41: u32 = 0x4be5b0u32;
                    let __t42: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t43: i32 = 0i32;
                    (m.call(
                        0x1383e0,
                        &[rt::sx(__t41), __t42 as i64 as u64, __t43 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t44: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t44)], &[]).0 as i32)
                    } >= 0i32))
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    return 1i32;
                }
            }
            _ => {}
        }
    }
    return 0i32;
}

fn create_save_file_33ec20__calc_xor(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = (sum
            ^ m.r_u32({
                let __t1: u32 = p;
                p = p.wrapping_add(4);
                __t1
            }));
        i = i.wrapping_add(1i32);
    }
    return sum;
}

fn create_save_file_33ec20__calc_sum(m: &mut Mem<'_>, mut p: u32, mut size: u32) -> u32 {
    let mut sum: u32 = 0u32;
    let mut i: i32 = 0i32;
    sum = 0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        sum = sum.wrapping_add(
            (m.r_u8({
                let __t1: u32 = p;
                p = p.wrapping_add(1);
                __t1
            }) as u32),
        );
        i = i.wrapping_add(1i32);
    }
    return sum;
}

pub(super) fn run_33ec20(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(create_save_file_33ec20_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::create_icon_file` at `0x33f1a0` (400 bytes), from `c_saveload/33f1a0_create_icon_file.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn create_icon_file_33f1a0(
    g: &mut dyn Guest,
    this: u32,
    name: u32,
    mem: u32,
    size: i32,
) -> i32 {
    let mut m = Mem::new(g);
    create_icon_file_33f1a0_body(&mut m, this, name, mem, size)
}

fn create_icon_file_33f1a0_body(
    m: &mut Mem<'_>,
    this: u32,
    mut name: u32,
    mut mem: u32,
    mut size: i32,
) -> i32 {
    let fp = m.enter(0x100);
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno3))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i16(
                    0x4be5b0u32.wrapping_add(2 /* classMEMCARD::mMode */),
                    0x200i16,
                );
                let _ = {
                    let __t2: u32 = 0x4be5b0u32.wrapping_add(0x20 /* classMEMCARD::mName */);
                    let __t3: u32 = name;
                    (m.call(0x127870, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as u32)
                };
            }
            1i32 => {
                if (({
                    let __t4: u32 = 0x4be5b0u32;
                    let __t5: i32 =
                        (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                    let __t6: i32 = 0i32;
                    (m.call(
                        0x138550,
                        &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } == 0i32)
                    && ({
                        let __t7: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t7)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t8 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                        {
                            let __a = __t8;
                            let __v = ((m.r_u8(__t8) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    let _ = {
                        let __t9: u32 = (fp + 0);
                        let __t10: u32 = ((0x4be5b0u32
                            .wrapping_add(0x220 /* classMEMCARD::mMc */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as u32)
                                .wrapping_mul(0x74),
                        ))
                        .wrapping_add(off!(MCD_INFO, path));
                        (m.call(0x127870, &[rt::sx(__t9), rt::sx(__t10)], &[]).0 as u32)
                    };
                    m.w_u32(
                        0x4be5b0u32.wrapping_add(0x18 /* classMEMCARD::mpBuf */),
                        mem,
                    );
                    m.w_i32(
                        0x4be5b0u32.wrapping_add(0x1c /* classMEMCARD::mSize */),
                        size,
                    );
                }
            }
            2i32 => {
                if (({
                    let __t11: u32 = 0x4be5b0u32;
                    let __t12: i32 =
                        (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                    let __t13: i32 = 0i32;
                    (m.call(
                        0x137f30,
                        &[rt::sx(__t11), __t12 as i64 as u64, __t13 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } == 0i32)
                    && ({
                        let __t14: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t14)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t15 = this.wrapping_add(off!(classSAVELOAD, mRno3));
                        {
                            let __a = __t15;
                            let __v = ((m.r_u8(__t15) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if (({
                    let __t16: u32 = 0x4be5b0u32;
                    let __t17: i32 =
                        (m.r_i8(this.wrapping_add(7 /* classSAVELOAD::mPort */)) as i32);
                    let __t18: i32 = 0i32;
                    (m.call(
                        0x1383e0,
                        &[rt::sx(__t16), __t17 as i64 as u64, __t18 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t19: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t19)], &[]).0 as i32)
                    } >= 0i32))
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    {
                        let __r = 1i32;
                        m.leave(fp);
                        return __r;
                    }
                }
            }
            _ => {}
        }
    }
    {
        let __r = 0i32;
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_33f1a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(create_icon_file_33f1a0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MCD_INFO, path) == 0x18);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
};

/// `classSAVELOAD::error_sub02` at `0x33fc10` (2336 bytes), from `c_saveload/33fc10_error_sub02.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn error_sub02_33fc10(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    error_sub02_33fc10_body(&mut m, this)
}

fn error_sub02_33fc10_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno))) as i32)
        {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            4i32 => 4,
            5i32 => 5,
            6i32 => 6,
            7i32 => 7,
            8i32 => 8,
            9i32 => 9,
            10i32 => 10,
            11i32 => 11,
            _ => 12,
        };
        if __entry <= 0 {
            m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
            if ({
                let __t1: u32 = 0x4be5b0u32;
                let __t2: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t3: i32 = 0i32;
                (m.call(
                    0x1388a0,
                    &[rt::sx(__t1), __t2 as i64 as u64, __t3 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
            {
                if ({
                    let __a = ((0x4be5b0u32.wrapping_add(0x228 /* classMEMCARD::mSlot */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x74),
                        ))
                    .wrapping_add(8 /* MCD_SLOT::mResult */);
                    m.r_i32(__a)
                } < (-4i32))
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 1i16);
                } else {
                    if (((m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus))) as i32) != 1i32)
                        && ({
                            let __a = ((0x4be5b0u32
                                .wrapping_add(0x228 /* classMEMCARD::mSlot */))
                            .wrapping_add(
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                    .wrapping_mul(0x74),
                            ))
                            .wrapping_add(4 /* MCD_SLOT::mFree */);
                            m.r_i32(__a)
                        } < 166i32))
                    {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 6i16);
                    } else {
                        {
                            let __t4 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                            {
                                let __a = __t4;
                                let __v = ((m.r_u8(__t4) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
            }
            break 's0;
        }
        if __entry <= 1 {
            if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                break 's0;
            }
            {
                let __t5 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                {
                    let __a = __t5;
                    let __v = ((m.r_u8(__t5) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            if ((m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus))) as i32) == 1i32) {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 3u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                {
                    let __t6: u32 = this;
                    let __t7: i32 = (if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                        as i32)
                        == 0i32)
                    {
                        35i32
                    } else {
                        79i32
                    });
                    error_sub02_33fc10__saveload_mess_set(m, __t6, __t7)
                };
            } else {
                if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                    {
                        let __t8: u32 = this;
                        let __t9: i32 = 2i32;
                        error_sub02_33fc10__saveload_mess_set(m, __t8, __t9)
                    };
                } else {
                    {
                        let __t10: u32 = this;
                        let __t11: i32 = 3i32;
                        error_sub02_33fc10__saveload_mess_set(m, __t10, __t11)
                    };
                }
            }
            {
                let __t12: u32 = 0x5000400u32;
                let __t13: u32 = (this as u32);
                let __t14: u32 = 0x0u32;
                let __t15: u32 = 0u32;
                let __t16: i8 = 0i8;
                let __t17: u8 = 0u8;
                {
                    let _ = m.call(
                        0x22ba60,
                        &[
                            rt::sx(__t12),
                            rt::sx(__t13),
                            rt::sx(__t14),
                            rt::sx(__t15),
                            __t16 as i64 as u64,
                            __t17 as u64,
                        ],
                        &[],
                    );
                }
            };
            break 's0;
        }
        if __entry <= 2 {
            if ({
                let __a = ((0x4be5b0u32.wrapping_add(0x228 /* classMEMCARD::mSlot */))
                    .wrapping_add(
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                            .wrapping_mul(0x74),
                    ))
                .wrapping_add(0x60 /* MCD_SLOT::mState */);
                m.r_i32(__a)
            } != 0)
            {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                break 's0;
            }
            's1: {
                match (m.r_i16(0x4f0830u32.wrapping_add(0x4f0e /* classMESSAGE::mAnswer */)) as i32)
                {
                    1i32 => {
                        {
                            let __t18 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                            {
                                let __a = __t18;
                                let __v = ((m.r_u8(__t18) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 2i16);
                        if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32)
                            == 0i32)
                        {
                            {
                                let __t19: u32 = this;
                                let __t20: i32 = 4i32;
                                error_sub02_33fc10__saveload_mess_set(m, __t19, __t20)
                            };
                        } else {
                            {
                                let __t21: u32 = this;
                                let __t22: i32 = 5i32;
                                error_sub02_33fc10__saveload_mess_set(m, __t21, __t22)
                            };
                        }
                        let _ = {
                            let __t23: u32 = ((0x4be5b0u32
                                .wrapping_add(0x228 /* classMEMCARD::mSlot */))
                            .wrapping_add(
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                    .wrapping_mul(0x74),
                            ))
                            .wrapping_add(0x10 /* MCD_SLOT::mDir */);
                            let __t24: u32 = 0x4a1390u32;
                            (m.call(0x127870, &[rt::sx(__t23), rt::sx(__t24)], &[]).0 as u32)
                        };
                    }
                    2i32 => {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        {
                            let __a = this.wrapping_add(off!(classSAVELOAD, mRno2));
                            let __v = ((if (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus)))
                                != 0)
                            {
                                3i32
                            } else {
                                4i32
                            }) as u8);
                            m.w_u8(__a, __v);
                        }
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                        if ((m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus))) as i32)
                            == 0i32)
                        {
                            {
                                let __t25: u32 = this;
                                let __t26: i32 = 7i32;
                                error_sub02_33fc10__saveload_mess_set(m, __t25, __t26)
                            };
                        }
                    }
                    _ => {}
                }
            }
            break 's0;
        }
        if __entry <= 3 {
            if ({
                let __t27: u32 = 0x4be5b0u32;
                let __t28: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t29: i32 = 0i32;
                (m.call(
                    0x1388a0,
                    &[rt::sx(__t27), __t28 as i64 as u64, __t29 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
            {
                if ({
                    let __t30: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t30)], &[]).0 as i32)
                } >= 0i32)
                {
                    {
                        let __t31 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                        {
                            let __a = __t31;
                            let __v = ((m.r_u8(__t31) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
                if (({
                    let __a = ((0x4be5b0u32.wrapping_add(0x228 /* classMEMCARD::mSlot */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x74),
                        ))
                    .wrapping_add(0xc /* MCD_SLOT::mFormat */);
                    m.r_i32(__a)
                } != 0)
                    && ({
                        let __a = ((0x4be5b0u32
                            .wrapping_add(0x228 /* classMEMCARD::mSlot */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x74),
                        ))
                        .wrapping_add(4 /* MCD_SLOT::mFree */);
                        m.r_i32(__a)
                    } < 166i32))
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 6i16);
                }
            }
            break 's0;
        }
        if __entry <= 4 {
            if ({
                let __t32: u32 = 0x4be5b0u32;
                let __t33: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t34: i32 = 0i32;
                (m.call(
                    0x137c00,
                    &[rt::sx(__t32), __t33 as i64 as u64, __t34 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
            {
                if ({
                    let __a = ((0x4be5b0u32.wrapping_add(0x228 /* classMEMCARD::mSlot */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x74),
                        ))
                    .wrapping_add(8 /* MCD_SLOT::mResult */);
                    m.r_i32(__a)
                } == (-4i32))
                {
                    {
                        let __t35 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                        {
                            let __a = __t35;
                            let __v = ((m.r_u8(__t35) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                } else {
                    if ({
                        let __t36: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t36)], &[]).0 as i32)
                    } >= 0i32)
                    {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 6u8);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 5 {
            if (({
                let __t37: u32 = 0x4be5b0u32;
                let __t38: i32 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                let __t39: i32 = 0i32;
                (m.call(
                    0x137a60,
                    &[rt::sx(__t37), __t38 as i64 as u64, __t39 as i64 as u64],
                    &[],
                )
                .0 as i32)
            } <= 0i32)
                && ({
                    let __t40: u32 = this;
                    (m.call(0x33f360, &[rt::sx(__t40)], &[]).0 as i32)
                } >= 0i32))
            {
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 4u8);
            }
            break 's0;
        }
        if __entry <= 6 {
            if ({
                let __t41: u32 = this;
                (m.call(0x33ec20, &[rt::sx(__t41)], &[]).0 as i32)
            } != 0)
            {
                {
                    let __t42 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                    {
                        let __a = __t42;
                        let __v = ((m.r_u8(__t42) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 7 {
            if ({
                let __t43: u32 = this;
                let __t44: u32 = 0x4a13a8u32;
                let __t45: u32 = m.r_u32(this.wrapping_add(off!(classSAVELOAD, mpIcon_data)));
                let __t46: i32 = m.r_i32(this.wrapping_add(off!(classSAVELOAD, mIcon_file_size)));
                (m.call(
                    0x33f1a0,
                    &[
                        rt::sx(__t43),
                        rt::sx(__t44),
                        rt::sx(__t45),
                        __t46 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            } != 0)
            {
                {
                    let __t47 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                    {
                        let __a = __t47;
                        let __v = ((m.r_u8(__t47) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 8 {
            {
                let __t48 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                {
                    let __a = __t48;
                    let __v = ((m.r_u8(__t48) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
        }
        if __entry <= 9 {
            if ({
                let __t49: u32 = this;
                let __t50: u32 = 0x4a13b8u32;
                let __t51: u32 =
                    m.r_u32((this.wrapping_add(off!(classSAVELOAD, mpIcon_data))).wrapping_add(4));
                let __t52: i32 = m.r_i32(
                    (this.wrapping_add(off!(classSAVELOAD, mIcon_file_size))).wrapping_add(4),
                );
                (m.call(
                    0x33f1a0,
                    &[
                        rt::sx(__t49),
                        rt::sx(__t50),
                        rt::sx(__t51),
                        __t52 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            } != 0)
            {
                {
                    let __t53 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                    {
                        let __a = __t53;
                        let __v = ((m.r_u8(__t53) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 10 {
            if ({
                let __t54: u32 = this;
                let __t55: u32 = 0x4a13c8u32;
                let __t56: u32 = 0x46f1e0u32;
                let __t57: i32 = 0x3c4i32;
                (m.call(
                    0x33f1a0,
                    &[
                        rt::sx(__t54),
                        rt::sx(__t55),
                        rt::sx(__t56),
                        __t57 as i64 as u64,
                    ],
                    &[],
                )
                .0 as i32)
            } != 0)
            {
                {
                    let __t58 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                    {
                        let __a = __t58;
                        let __v = ((m.r_u8(__t58) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let (__d, __s) = (
                        this.wrapping_add(0x84 /* classSAVELOAD::mSystem */),
                        0x55b930u32,
                    );
                    copy_saveload_system(m, __d, __s);
                }
                {
                    let (__d, __s) = (
                        (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x200),
                        ),
                        0x55c160u32,
                    );
                    m.copy(__d, __s, 0x200);
                }
                {
                    let (__d, __s) = (
                        this.wrapping_add(0xca8 /* classSAVELOAD::mUser */),
                        0x55c360u32,
                    );
                    m.copy(__d, __s, 0x1380);
                }
                {
                    let __t59: u32 = this;
                    {
                        let _ = m.call(0x33d080, &[rt::sx(__t59)], &[]);
                    }
                };
                {
                    let __t60: u32 = this;
                    let __t61: i32 = 6i32;
                    error_sub02_33fc10__saveload_mess_set(m, __t60, __t61)
                };
                {
                    let __t62: u32 = 0x12000400u32;
                    let __t63: u32 = (this as u32);
                    let __t64: u32 = 0x0u32;
                    let __t65: u32 = 0u32;
                    let __t66: i8 = 0i8;
                    let __t67: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t62),
                                rt::sx(__t63),
                                rt::sx(__t64),
                                rt::sx(__t65),
                                __t66 as i64 as u64,
                                __t67 as u64,
                            ],
                            &[],
                        );
                    }
                };
                m.w_u8(
                    this.wrapping_add(off!(classSAVELOAD, mSys_save_comp_flag)),
                    1u8,
                );
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
            }
            break 's0;
        }
        if __entry <= 11 {
            if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                break 's0;
            }
            if ((m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus))) as i32) != 0i32) {
                if ((m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus))) as i32) != 3i32) {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 1u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    let _ = {
                        let __t68: u32 = ((0x4be5b0u32
                            .wrapping_add(0x228 /* classMEMCARD::mSlot */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x74),
                        ))
                        .wrapping_add(0x10 /* MCD_SLOT::mDir */);
                        let __t69: u32 = 0x4a1390u32;
                        (m.call(0x127870, &[rt::sx(__t68), rt::sx(__t69)], &[]).0 as u32)
                    };
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t70: u32 = this;
                            let __t71: i32 = 31i32;
                            error_sub02_33fc10__saveload_mess_set(m, __t70, __t71)
                        };
                    } else {
                        {
                            let __t72: u32 = this;
                            let __t73: i32 = 32i32;
                            error_sub02_33fc10__saveload_mess_set(m, __t72, __t73)
                        };
                    }
                } else {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                }
            } else {
                {
                    let __t74 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                    {
                        let __a = __t74;
                        let __v = ((m.r_u8(__t74) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_rno)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
            }
            break 's0;
        }
    }
}

fn error_sub02_33fc10__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    if ((no == 31i32) || (no == 31i32)) {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 70i16);
    } else {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    }
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_33fc10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        error_sub02_33fc10_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_rno) == 0x5);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_proc_flag) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_rno) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mIcon_file_size) == 0x3c);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mProcess_id) == 0x12);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mStatus) == 0x6);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSys_save_comp_flag) == 0x52);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mpIcon_data) == 0x30);
};

/// `classSAVELOAD::error_sub01` at `0x340530` (1528 bytes), from `c_saveload/340530_error_sub01.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn error_sub01_340530(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    error_sub01_340530_body(&mut m, this)
}

fn error_sub01_340530_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno))) as i32) {
            0i32 => {
                if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                    break 's0;
                }
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
                's1: {
                    match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus))) as i32) {
                        0i32 => {
                            if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32)
                                == 0i32)
                            {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t2: u32 = 0x4f0830u32;
                                    let __t3: i16 = 10i16;
                                    let __t4: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t5: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t2),
                                            __t3 as i64 as u64,
                                            __t4 as u64,
                                            rt::sx(__t5),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            } else {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t6: u32 = 0x4f0830u32;
                                    let __t7: i16 = 11i16;
                                    let __t8: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t9: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t6),
                                            __t7 as i64 as u64,
                                            __t8 as u64,
                                            rt::sx(__t9),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            }
                        }
                        1i32 => {
                            if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32)
                                == 0i32)
                            {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t10: u32 = 0x4f0830u32;
                                    let __t11: i16 = 36i16;
                                    let __t12: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t13: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t10),
                                            __t11 as i64 as u64,
                                            __t12 as u64,
                                            rt::sx(__t13),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            } else {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t14: u32 = 0x4f0830u32;
                                    let __t15: i16 = 37i16;
                                    let __t16: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t17: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t14),
                                            __t15 as i64 as u64,
                                            __t16 as u64,
                                            rt::sx(__t17),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            }
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 3u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                        }
                        2i32 | 3i32 => {
                            if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32)
                                == 0i32)
                            {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t18: u32 = 0x4f0830u32;
                                    let __t19: i16 = 10i16;
                                    let __t20: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t21: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t18),
                                            __t19 as i64 as u64,
                                            __t20 as u64,
                                            rt::sx(__t21),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            } else {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t22: u32 = 0x4f0830u32;
                                    let __t23: i16 = 11i16;
                                    let __t24: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t25: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t22),
                                            __t23 as i64 as u64,
                                            __t24 as u64,
                                            rt::sx(__t25),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            }
                        }
                        _ => {}
                    }
                }
                {
                    let __t26: u32 = 0x5000400u32;
                    let __t27: u32 = (this as u32);
                    let __t28: u32 = 0x0u32;
                    let __t29: u32 = 0u32;
                    let __t30: i8 = 0i8;
                    let __t31: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t26),
                                rt::sx(__t27),
                                rt::sx(__t28),
                                rt::sx(__t29),
                                __t30 as i64 as u64,
                                __t31 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
            1i32 => {
                if ({
                    let __a = ((0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x74),
                        ))
                    .wrapping_add(0x50 /* MCD_SLOT::mState */);
                    m.r_i32(__a)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                's1: {
                    match (m.r_i16(0x4f0830u32.wrapping_add(0x4f0e /* classMESSAGE::mAnswer */))
                        as i32)
                    {
                        1i32 => {
                            {
                                let __t32 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                                {
                                    let __a = __t32;
                                    let __v = ((m.r_u8(__t32) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 1i16);
                            if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32)
                                == 0i32)
                            {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t33: u32 = 0x4f0830u32;
                                    let __t34: i16 = 12i16;
                                    let __t35: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t36: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t33),
                                            __t34 as i64 as u64,
                                            __t35 as u64,
                                            rt::sx(__t36),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            } else {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t37: u32 = 0x4f0830u32;
                                    let __t38: i16 = 13i16;
                                    let __t39: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t40: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t37),
                                            __t38 as i64 as u64,
                                            __t39 as u64,
                                            rt::sx(__t40),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            }
                        }
                        2i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                            {
                                let __a = this.wrapping_add(off!(classSAVELOAD, mRno2));
                                let __v = ((if (m
                                    .r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus)))
                                    != 0)
                                {
                                    3i32
                                } else {
                                    4i32
                                }) as u8);
                                m.w_u8(__a, __v);
                            }
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                            if ((m.r_u8(this.wrapping_add(off!(classSAVELOAD, mStatus))) as i32)
                                == 0i32)
                            {
                                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                                let _ = {
                                    let __t41: u32 = 0x4f0830u32;
                                    let __t42: i16 = 7i16;
                                    let __t43: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                        5i32
                                    } else {
                                        2i32
                                    }) as u8);
                                    let __t44: u32 = 0u32;
                                    (m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t41),
                                            __t42 as i64 as u64,
                                            __t43 as u64,
                                            rt::sx(__t44),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                            }
                        }
                        _ => {}
                    }
                }
            }
            2i32 => {
                if (({
                    let __t45: u32 = 0x4be5b0u32;
                    let __t46: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t47: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t45), __t46 as i64 as u64, __t47 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t48: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t48)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t49 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                        {
                            let __a = __t49;
                            let __v = ((m.r_u8(__t49) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if ({
                    let __t50: u32 = 0x4be5b0u32;
                    let __t51: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t52: i32 = 0i32;
                    (m.call(
                        0x138720,
                        &[rt::sx(__t50), __t51 as i64 as u64, __t52 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                {
                    if ({
                        let __t53: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t53)], &[]).0 as i32)
                    } >= 0i32)
                    {
                        {
                            let __t54 = this.wrapping_add(off!(classSAVELOAD, mErr_rno));
                            {
                                let __a = __t54;
                                let __v = ((m.r_u8(__t54) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                        let _ = {
                            let __t55: u32 = 0x4f0830u32;
                            let __t56: i16 = 14i16;
                            let __t57: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                5i32
                            } else {
                                2i32
                            }) as u8);
                            let __t58: u32 = 0u32;
                            (m.call(
                                0x218760,
                                &[
                                    rt::sx(__t55),
                                    __t56 as i64 as u64,
                                    __t57 as u64,
                                    rt::sx(__t58),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                        {
                            let __t59: u32 = 0x12000400u32;
                            let __t60: u32 = (this as u32);
                            let __t61: u32 = 0x0u32;
                            let __t62: u32 = 0u32;
                            let __t63: i8 = 0i8;
                            let __t64: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t59),
                                        rt::sx(__t60),
                                        rt::sx(__t61),
                                        rt::sx(__t62),
                                        __t63 as i64 as u64,
                                        __t64 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
                    } else {
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                        let _ = {
                            let __t65: u32 = 0x4f0830u32;
                            let __t66: i16 = 73i16;
                            let __t67: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                5i32
                            } else {
                                2i32
                            }) as u8);
                            let __t68: u32 = 0u32;
                            (m.call(
                                0x218760,
                                &[
                                    rt::sx(__t65),
                                    __t66 as i64 as u64,
                                    __t67 as u64,
                                    rt::sx(__t68),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                        {
                            let __t69: u32 = 0x5000400u32;
                            let __t70: u32 = (this as u32);
                            let __t71: u32 = 0x0u32;
                            let __t72: u32 = 0u32;
                            let __t73: i8 = 0i8;
                            let __t74: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t69),
                                        rt::sx(__t70),
                                        rt::sx(__t71),
                                        rt::sx(__t72),
                                        __t73 as i64 as u64,
                                        __t74 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
            }
            4i32 => {
                if ({
                    let __a = ((0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */))
                        .wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                .wrapping_mul(0x74),
                        ))
                    .wrapping_add(0x50 /* MCD_SLOT::mState */);
                    m.r_i32(__a)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                    break 's0;
                }
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 1u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 3u8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 4i16);
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 2i16);
                if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t75: u32 = 0x4f0830u32;
                        let __t76: i16 = 4i16;
                        let __t77: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t78: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[
                                rt::sx(__t75),
                                __t76 as i64 as u64,
                                __t77 as u64,
                                rt::sx(__t78),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                } else {
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t79: u32 = 0x4f0830u32;
                        let __t80: i16 = 5i16;
                        let __t81: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t82: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[
                                rt::sx(__t79),
                                __t80 as i64 as u64,
                                __t81 as u64,
                                rt::sx(__t82),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
                let _ = {
                    let __t83: u32 = (0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mDir */;
                    let __t84: u32 = 0x4a1390u32;
                    (m.call(0x127870, &[rt::sx(__t83), rt::sx(__t84)], &[]).0 as u32)
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_340530(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        error_sub01_340530_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_proc_flag) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_rno) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mProcess_id) == 0x12);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mStatus) == 0x6);
};

/// `classSAVELOAD::sys_save_sub02` at `0x340df0` (664 bytes), from `c_saveload/340df0_sys_save_sub02.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn sys_save_sub02_340df0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    sys_save_sub02_340df0_body(&mut m, this)
}

fn sys_save_sub02_340df0_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                    {
                        let __t2: u32 = this;
                        let __t3: i32 = 49i32;
                        sys_save_sub02_340df0__saveload_mess_set(m, __t2, __t3)
                    };
                } else {
                    {
                        let __t4: u32 = this;
                        let __t5: i32 = 50i32;
                        sys_save_sub02_340df0__saveload_mess_set(m, __t4, __t5)
                    };
                }
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 4i16);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 3u8);
            }
            1i32 => {
                if ({
                    let __t6: u32 = this;
                    (m.call(0x33e0a0, &[rt::sx(__t6)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t7 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t7;
                            let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0x84 /* classSAVELOAD::mSystem */),
                            0x55b930u32,
                        );
                        copy_saveload_system(m, __d, __s);
                    }
                    {
                        let __t8: u32 = this;
                        {
                            let _ = m.call(0x33d080, &[rt::sx(__t8)], &[]);
                        }
                    };
                }
            }
            2i32 => {
                if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                    break 's0;
                }
                {
                    let __t9 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t9;
                        let __v = ((m.r_u8(__t9) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                    {
                        let __t10: u32 = this;
                        let __t11: i32 = 51i32;
                        sys_save_sub02_340df0__saveload_mess_set(m, __t10, __t11)
                    };
                } else {
                    {
                        let __t12: u32 = this;
                        let __t13: i32 = 51i32;
                        sys_save_sub02_340df0__saveload_mess_set(m, __t12, __t13)
                    };
                }
                {
                    let __t14: u32 = 0x12000400u32;
                    let __t15: u32 = (this as u32);
                    let __t16: u32 = 0x0u32;
                    let __t17: u32 = 0u32;
                    let __t18: i8 = 0i8;
                    let __t19: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t14),
                                rt::sx(__t15),
                                rt::sx(__t16),
                                rt::sx(__t17),
                                __t18 as i64 as u64,
                                __t19 as u64,
                            ],
                            &[],
                        );
                    }
                };
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
                m.w_u8(
                    this.wrapping_add(off!(classSAVELOAD, mSys_save_comp_flag)),
                    1u8,
                );
            }
            3i32 => {
                if ((m.r_i16(0x4f5742u32) as i32) == 0i32) {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno0)), 3u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    {
                        let __t20: u32 = 0x4f0830u32;
                        {
                            let _ = m.call(0x218eb0, &[rt::sx(__t20)], &[]);
                        }
                    };
                }
            }
            _ => {}
        }
    }
}

fn sys_save_sub02_340df0__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    if ((no == 31i32) || (no == 31i32)) {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 70i16);
    } else {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    }
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_340df0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        sys_save_sub02_340df0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_status) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mProcess_id) == 0x12);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSys_save_comp_flag) == 0x52);
};

/// `classSAVELOAD::sys_save_sub01` at `0x341090` (768 bytes), from `c_saveload/341090_sys_save_sub01.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn sys_save_sub01_341090(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    sys_save_sub01_341090_body(&mut m, this)
}

fn sys_save_sub01_341090_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                if (({
                    let __t1: u32 = 0x4be5b0u32;
                    let __t2: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t3: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t1), __t2 as i64 as u64, __t3 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t4: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t4)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t5 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t5;
                            let __v = ((m.r_u8(__t5) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            1i32 => {
                if (({
                    let __t6: u32 = 0x4be5b0u32;
                    let __t7: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t8: i32 = 0i32;
                    (m.call(
                        0x137c00,
                        &[rt::sx(__t6), __t7 as i64 as u64, __t8 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t9: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t9)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t10 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t10;
                            let __v = ((m.r_u8(__t10) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if (!({
                    let __t11: u32 = 0x4be5b0u32;
                    let __t12: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t13: i32 = 0i32;
                    (m.call(
                        0x137d90,
                        &[rt::sx(__t11), __t12 as i64 as u64, __t13 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                    && ({
                        let __t14: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t14)], &[]).0 as i32)
                    } >= 0i32))
                {
                    if (({
                        let __t15: u32 = 0x4be5b0u32;
                        let __t16: i32 =
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                        let __t17: u32 = 0x4a1330u32;
                        (m.call(
                            0x1379a0,
                            &[rt::sx(__t15), __t16 as i64 as u64, rt::sx(__t17)],
                            &[],
                        )
                        .0 as i32)
                    } < 0i32)
                        || ({
                            let __t18: u32 = 0x4be5b0u32;
                            let __t19: i32 =
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                            let __t20: u32 = 0x4a1410u32;
                            (m.call(
                                0x1379a0,
                                &[rt::sx(__t18), __t19 as i64 as u64, rt::sx(__t20)],
                                &[],
                            )
                            .0 as i32)
                        } < 0i32))
                    {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 4i16);
                    } else {
                        {
                            let __t21 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                            {
                                let __a = __t21;
                                let __v = ((m.r_u8(__t21) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
            }
            3i32 => {
                if ({
                    let __t22: u32 = this;
                    (m.call(0x33e5e0, &[rt::sx(__t22)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t23 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t23;
                            let __v = ((m.r_u8(__t23) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let (__d, __s) = (
                            (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                    .wrapping_mul(0x200),
                            ),
                            0x55c160u32,
                        );
                        m.copy(__d, __s, 0x200);
                    }
                }
            }
            4i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t24 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t24;
                            let __v = ((m.r_u8(__t24) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t25: u32 = 0x4f0830u32;
                        let __t26: i16 = 93i16;
                        let __t27: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t28: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[
                                rt::sx(__t25),
                                __t26 as i64 as u64,
                                __t27 as u64,
                                rt::sx(__t28),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
            }
            5i32 => {
                if ({
                    let __a = (0x4be5b0u32.wrapping_add(0x288 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mState */;
                    m.r_i32(__a)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                's1: {
                    match (m.r_i16(0x4f0830u32.wrapping_add(0x4f0e /* classMESSAGE::mAnswer */))
                        as i32)
                    {
                        1i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 2u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                        }
                        2i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                            return;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn run_341090(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        sys_save_sub01_341090_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_proc_flag) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::sys_save_sub00` at `0x341390` (960 bytes), from `c_saveload/341390_sys_save_sub00.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn sys_save_sub00_341390(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    sys_save_sub00_341390_body(&mut m, this)
}

fn sys_save_sub00_341390_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)), 0i8);
                {
                    let __t2: u32 = this;
                    let __t3: i32 = 29i32;
                    sys_save_sub00_341390__saveload_mess_set(m, __t2, __t3)
                };
            }
            1i32 => {
                if ({
                    let __t4: u32 = 0x4be5b0u32;
                    let __t5: i32 = 0i32;
                    let __t6: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                {
                    {
                        let __t7 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t7;
                            let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if ({
                    let __t8: u32 = 0x4be5b0u32;
                    let __t9: i32 = 1i32;
                    let __t10: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t8), __t9 as i64 as u64, __t10 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                {
                    {
                        let __t11 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t11;
                            let __v = ((m.r_u8(__t11) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                    break 's0;
                }
                {
                    let __t12 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t12;
                        let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 1u8);
                {
                    let __t13: u32 = this;
                    let __t14: i32 = 30i32;
                    sys_save_sub00_341390__saveload_mess_set(m, __t13, __t14)
                };
            }
            4i32 => {
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 48u32) != 0) {
                    {
                        let __t15 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                        {
                            let __a = __t15;
                            let __v = ((m.r_i8(__t15) as i32).wrapping_add(1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t16 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                        {
                            let __a = __t16;
                            let __v = (((m.r_i8(__t16) as i32) & 1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t17: u32 = 0x3000400u32;
                        let __t18: u32 = (this as u32);
                        let __t19: u32 = 0x0u32;
                        let __t20: u32 = 0u32;
                        let __t21: i8 = 0i8;
                        let __t22: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t17),
                                    rt::sx(__t18),
                                    rt::sx(__t19),
                                    rt::sx(__t20),
                                    __t21 as i64 as u64,
                                    __t22 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 1u32) != 0) {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 1u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                    let _ = {
                        let __t23: u32 = (0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mDir */;
                        let __t24: u32 = 0x4a1390u32;
                        (m.call(0x127870, &[rt::sx(__t23), rt::sx(__t24)], &[]).0 as u32)
                    };
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t25: u32 = this;
                            let __t26: i32 = 31i32;
                            sys_save_sub00_341390__saveload_mess_set(m, __t25, __t26)
                        };
                    } else {
                        {
                            let __t27: u32 = this;
                            let __t28: i32 = 32i32;
                            sys_save_sub00_341390__saveload_mess_set(m, __t27, __t28)
                        };
                    }
                    {
                        let __t29: u32 = 0x4000400u32;
                        let __t30: u32 = (this as u32);
                        let __t31: u32 = 0x0u32;
                        let __t32: u32 = 0u32;
                        let __t33: i8 = 0i8;
                        let __t34: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t29),
                                    rt::sx(__t30),
                                    rt::sx(__t31),
                                    rt::sx(__t32),
                                    __t33 as i64 as u64,
                                    __t34 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                } else {
                    if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 2u32) != 0) {
                        if (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mSys_save_comp_flag)))
                            != 0)
                        {
                            {
                                let __t35 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                                {
                                    let __a = __t35;
                                    let __v = ((m.r_u8(__t35) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        } else {
                            {
                                let __t36 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                                {
                                    let __a = __t36;
                                    let __v = ((m.r_u8(__t36) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            {
                                let __t37: u32 = 0x6000400u32;
                                let __t38: u32 = (this as u32);
                                let __t39: u32 = 0x0u32;
                                let __t40: u32 = 0u32;
                                let __t41: i8 = 0i8;
                                let __t42: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t37),
                                            rt::sx(__t38),
                                            rt::sx(__t39),
                                            rt::sx(__t40),
                                            __t41 as i64 as u64,
                                            __t42 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t43: u32 = this;
                                let __t44: i32 = 96i32;
                                sys_save_sub00_341390__saveload_mess_set(m, __t43, __t44)
                            };
                        }
                    }
                }
            }
            5i32 => {
                if ((m.r_i32(
                    (0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */))
                        .wrapping_add(0x50 /* MCD_SLOT::mState */),
                ) > 0i32)
                    || (m.r_i32(
                        ((0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */))
                            .wrapping_add(0x74))
                        .wrapping_add(0x50 /* MCD_SLOT::mState */),
                    ) > 0i32))
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                's1: {
                    match (m.r_i16(0x4f573eu32) as i32) {
                        1i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 3u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                            m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 0i16);
                        }
                        2i32 => {
                            {
                                let __t45 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                                {
                                    let __a = __t45;
                                    let __v = ((m.r_u8(__t45) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

fn sys_save_sub00_341390__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    if (no == 31i32) {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 70i16);
    } else {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    }
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_341390(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        sys_save_sub00_341390_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_status) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_proc_flag) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mPad_trg) == 0x24);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSys_save_comp_flag) == 0x52);
};

/// `classSAVELOAD::save_sub02` at `0x3420a0` (1016 bytes), from `c_saveload/3420a0_save_sub02.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn save_sub02_3420a0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    save_sub02_3420a0_body(&mut m, this)
}

fn save_sub02_3420a0_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                    {
                        let __t2: u32 = this;
                        let __t3: i32 = 49i32;
                        save_sub02_3420a0__saveload_mess_set(m, __t2, __t3)
                    };
                } else {
                    {
                        let __t4: u32 = this;
                        let __t5: i32 = 50i32;
                        save_sub02_3420a0__saveload_mess_set(m, __t4, __t5)
                    };
                }
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 4i16);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 3u8);
            }
            1i32 => {
                if ({
                    let __t6: u32 = this;
                    (m.call(0x33dbd0, &[rt::sx(__t6)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t7 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t7;
                            let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    if ((m.r_u16(this.wrapping_add(off!(classSAVELOAD, mSave_count))) as i32)
                        < 0x3e7i32)
                    {
                        {
                            let __t8 = this.wrapping_add(off!(classSAVELOAD, mSave_count));
                            {
                                let __a = __t8;
                                let __v = ((m.r_u16(__t8) as i32).wrapping_add(1i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0x84 /* classSAVELOAD::mSystem */),
                            0x55b930u32,
                        );
                        copy_saveload_system(m, __d, __s);
                    }
                    {
                        let (__d, __s) = (
                            (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                    .wrapping_mul(0x200),
                            ),
                            0x55c160u32,
                        );
                        m.copy(__d, __s, 0x200);
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0xca8 /* classSAVELOAD::mUser */),
                            0x55c360u32,
                        );
                        m.copy(__d, __s, 0x1380);
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0x2028 /* classSAVELOAD::mUser_bak */),
                            this.wrapping_add(0xca8 /* classSAVELOAD::mUser */),
                        );
                        m.copy(__d, __s, 0x1380);
                    }
                    {
                        let __t9: u32 = this;
                        {
                            let _ = m.call(0x33d080, &[rt::sx(__t9)], &[]);
                        }
                    };
                    {
                        let __a = 0x4be2d8u32;
                        let __v = (((m.r_u8(0x4be2d8u32) as i32) | 3i32) as u8);
                        m.w_u8(__a, __v);
                    }
                    let _ = {
                        let __t10: u32 = 0x552f60u32;
                        let __t11: u32 = 0x551c00u32;
                        let __t12: u32 = 0x1360u32;
                        (m.call(
                            0x125ba0,
                            &[rt::sx(__t10), rt::sx(__t11), rt::sx(__t12)],
                            &[],
                        )
                        .0 as u32)
                    };
                }
            }
            2i32 => {
                if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                    break 's0;
                }
                {
                    let __t13 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t13;
                        let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __t14: u32 = this;
                    let __t15: i32 = 51i32;
                    save_sub02_3420a0__saveload_mess_set(m, __t14, __t15)
                };
                {
                    let __t16: u32 = 0x12000400u32;
                    let __t17: u32 = (this as u32);
                    let __t18: u32 = 0x0u32;
                    let __t19: u32 = 0u32;
                    let __t20: i8 = 0i8;
                    let __t21: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t16),
                                rt::sx(__t17),
                                rt::sx(__t18),
                                rt::sx(__t19),
                                __t20 as i64 as u64,
                                __t21 as u64,
                            ],
                            &[],
                        );
                    }
                };
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
            }
            3i32 => {
                if ((m.r_i16(0x4f5742u32) as i32) == 0i32) {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno0)), 3u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                }
            }
            _ => {}
        }
    }
}

fn save_sub02_3420a0__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    if ((no == 31i32) || (no == 31i32)) {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 70i16);
    } else {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    }
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_3420a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        save_sub02_3420a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_status) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mProcess_id) == 0x12);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSave_count) == 0x48);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::save_sub01` at `0x3424a0` (1364 bytes), from `c_saveload/3424a0_save_sub01.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn save_sub01_3424a0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    save_sub01_3424a0_body(&mut m, this)
}

fn save_sub01_3424a0_body(m: &mut Mem<'_>, this: u32) {
    let mut pIdx: u32 = 0u32;
    pIdx = (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(
        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x200),
    );
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                m.w_i8(
                    this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)),
                    0i8,
                );
                if (({
                    let __t1: u32 = 0x4be5b0u32;
                    let __t2: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t3: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t1), __t2 as i64 as u64, __t3 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t4: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t4)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t5 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t5;
                            let __v = ((m.r_u8(__t5) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            1i32 => {
                if (({
                    let __t6: u32 = 0x4be5b0u32;
                    let __t7: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t8: i32 = 0i32;
                    (m.call(
                        0x137c00,
                        &[rt::sx(__t6), __t7 as i64 as u64, __t8 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t9: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t9)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t10 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t10;
                            let __v = ((m.r_u8(__t10) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if (!({
                    let __t11: u32 = 0x4be5b0u32;
                    let __t12: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t13: i32 = 0i32;
                    (m.call(
                        0x137d90,
                        &[rt::sx(__t11), __t12 as i64 as u64, __t13 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                    && ({
                        let __t14: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t14)], &[]).0 as i32)
                    } >= 0i32))
                {
                    if (({
                        let __t15: u32 = 0x4be5b0u32;
                        let __t16: i32 =
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                        let __t17: u32 = 0x4a1330u32;
                        (m.call(
                            0x1379a0,
                            &[rt::sx(__t15), __t16 as i64 as u64, rt::sx(__t17)],
                            &[],
                        )
                        .0 as i32)
                    } < 0i32)
                        || ({
                            let __t18: u32 = 0x4be5b0u32;
                            let __t19: i32 =
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                            let __t20: u32 = 0x4a1410u32;
                            (m.call(
                                0x1379a0,
                                &[rt::sx(__t18), __t19 as i64 as u64, rt::sx(__t20)],
                                &[],
                            )
                            .0 as i32)
                        } < 0i32))
                    {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 4i16);
                    } else {
                        {
                            let __t21 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                            {
                                let __a = __t21;
                                let __v = ((m.r_u8(__t21) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
            }
            3i32 => {
                if ({
                    let __t22: u32 = this;
                    (m.call(0x33e930, &[rt::sx(__t22)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t23 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t23;
                            let __v = ((m.r_u8(__t23) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            4i32 => {
                if ({
                    let __t24: u32 = this;
                    (m.call(0x33e5e0, &[rt::sx(__t24)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t25 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t25;
                            let __v = ((m.r_u8(__t25) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let (__d, __s) = (
                            (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                    .wrapping_mul(0x200),
                            ),
                            0x55c160u32,
                        );
                        m.copy(__d, __s, 0x200);
                    }
                }
            }
            5i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t26 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t26;
                            let __v = ((m.r_u8(__t26) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 2u8);
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t27: u32 = 0x4f0830u32;
                        let __t28: i16 = 47i16;
                        let __t29: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t30: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[
                                rt::sx(__t27),
                                __t28 as i64 as u64,
                                __t29 as u64,
                                rt::sx(__t30),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
            }
            6i32 => {
                if ({
                    let __a = (0x4be5b0u32.wrapping_add(0x288 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mState */;
                    m.r_i32(__a)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                if (((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_rep))) & 32u32) != 0)
                    && (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) != 0))
                {
                    {
                        let __t31 = this.wrapping_add(off!(classSAVELOAD, mFile_no));
                        {
                            let __a = __t31;
                            let __v = ((m.r_i8(__t31) as i32).wrapping_sub(1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                        < (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)))
                            as i32))
                    {
                        {
                            let __a = this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no));
                            let __v = m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)));
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t32: u32 = 0x3000400u32;
                        let __t33: u32 = (this as u32);
                        let __t34: u32 = 0x0u32;
                        let __t35: u32 = 0u32;
                        let __t36: i8 = 0i8;
                        let __t37: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                    rt::sx(__t34),
                                    rt::sx(__t35),
                                    __t36 as i64 as u64,
                                    __t37 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
                if (((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_rep))) & 16u32) != 0)
                    && ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32) < 9i32))
                {
                    {
                        let __t38 = this.wrapping_add(off!(classSAVELOAD, mFile_no));
                        {
                            let __a = __t38;
                            let __v = ((m.r_i8(__t38) as i32).wrapping_add(1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                        .wrapping_sub(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)))
                                as i32),
                        )
                        > 3i32)
                    {
                        {
                            let __a = this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no));
                            let __v = ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)))
                                as i32)
                                .wrapping_sub(3i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t39: u32 = 0x3000400u32;
                        let __t40: u32 = (this as u32);
                        let __t41: u32 = 0x0u32;
                        let __t42: u32 = 0u32;
                        let __t43: i8 = 0i8;
                        let __t44: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t39),
                                    rt::sx(__t40),
                                    rt::sx(__t41),
                                    rt::sx(__t42),
                                    __t43 as i64 as u64,
                                    __t44 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 1u32) != 0) {
                    {
                        let __t45 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t45;
                            let __v = ((m.r_u8(__t45) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    if ({
                        let __a = pIdx.wrapping_add(
                            ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                                .wrapping_mul(48i32) as u32),
                        );
                        m.r_u8(__a)
                    } != 0)
                    {
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                        let _ = {
                            let __t46: u32 = 0x4f0830u32;
                            let __t47: i16 = 55i16;
                            let __t48: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                5i32
                            } else {
                                2i32
                            }) as u8);
                            let __t49: u32 = 0u32;
                            (m.call(
                                0x218760,
                                &[
                                    rt::sx(__t46),
                                    __t47 as i64 as u64,
                                    __t48 as u64,
                                    rt::sx(__t49),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    } else {
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                        let _ = {
                            let __t50: u32 = 0x4f0830u32;
                            let __t51: i16 = 48i16;
                            let __t52: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                5i32
                            } else {
                                2i32
                            }) as u8);
                            let __t53: u32 = 0u32;
                            (m.call(
                                0x218760,
                                &[
                                    rt::sx(__t50),
                                    __t51 as i64 as u64,
                                    __t52 as u64,
                                    rt::sx(__t53),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    {
                        let __t54: u32 = 0x4000400u32;
                        let __t55: u32 = (this as u32);
                        let __t56: u32 = 0x0u32;
                        let __t57: u32 = 0u32;
                        let __t58: i8 = 0i8;
                        let __t59: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t54),
                                    rt::sx(__t55),
                                    rt::sx(__t56),
                                    rt::sx(__t57),
                                    __t58 as i64 as u64,
                                    __t59 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                } else {
                    if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 2u32) != 0) {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 3u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 0i16);
                        {
                            let __t60: u32 = 0x6000400u32;
                            let __t61: u32 = (this as u32);
                            let __t62: u32 = 0x0u32;
                            let __t63: u32 = 0u32;
                            let __t64: i8 = 0i8;
                            let __t65: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t60),
                                        rt::sx(__t61),
                                        rt::sx(__t62),
                                        rt::sx(__t63),
                                        __t64 as i64 as u64,
                                        __t65 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
            }
            7i32 => {
                if ({
                    let __a = (0x4be5b0u32.wrapping_add(0x288 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mState */;
                    m.r_i32(__a)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                's1: {
                    match (m.r_i16(0x4f0830u32.wrapping_add(0x4f0e /* classMESSAGE::mAnswer */))
                        as i32)
                    {
                        1i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 2u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                        }
                        2i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 1u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 5u8);
                            m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 0i16);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn run_3424a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        save_sub01_3424a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_status) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_top_file_no) == 0x5d);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_proc_flag) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mPad_rep) == 0x28);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mPad_trg) == 0x24);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::save_sub00` at `0x342a00` (968 bytes), from `c_saveload/342a00_save_sub00.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn save_sub00_342a00(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    save_sub00_342a00_body(&mut m, this)
}

fn save_sub00_342a00_body(m: &mut Mem<'_>, this: u32) {
    let mut j: i32 = 0i32;
    let mut q: u32 = 0u32;
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i8(
                    this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)),
                    0i8,
                );
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)), 0i8);
                {
                    let __t2: u32 = this;
                    let __t3: i32 = 29i32;
                    save_sub00_342a00__saveload_mess_set(m, __t2, __t3)
                };
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 0u8);
            }
            1i32 => {
                if ({
                    let __t4: u32 = 0x4be5b0u32;
                    let __t5: i32 = 0i32;
                    let __t6: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                {
                    {
                        let __t7 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t7;
                            let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if ({
                    let __t8: u32 = 0x4be5b0u32;
                    let __t9: i32 = 1i32;
                    let __t10: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t8), __t9 as i64 as u64, __t10 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                {
                    {
                        let __t11 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t11;
                            let __v = ((m.r_u8(__t11) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                    break 's0;
                }
                {
                    let __t12 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t12;
                        let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 1u8);
                {
                    let __t13: u32 = this;
                    let __t14: i32 = 30i32;
                    save_sub00_342a00__saveload_mess_set(m, __t13, __t14)
                };
                {
                    let __t15: u32 = this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */);
                    let __t16: u32 = 0x200u32;
                    save_sub00_342a00__mem_clear(m, __t15, __t16)
                };
                {
                    q = (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(0x200);
                    j = 0i32;
                    'l1: loop {
                        m.step();
                        if !((j as u32) < 0x200u32) {
                            break;
                        }
                        m.w_i8(
                            {
                                let __t17: u32 = q;
                                q = q.wrapping_add(1);
                                __t17
                            },
                            0i8,
                        );
                        j = j.wrapping_add(1i32);
                    }
                }
            }
            4i32 => {
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 48u32) != 0) {
                    {
                        let __t18 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                        {
                            let __a = __t18;
                            let __v = ((m.r_i8(__t18) as i32).wrapping_add(1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t19 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                        {
                            let __a = __t19;
                            let __v = (((m.r_i8(__t19) as i32) & 1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t20: u32 = 0x3000400u32;
                        let __t21: u32 = (this as u32);
                        let __t22: u32 = 0x0u32;
                        let __t23: u32 = 0u32;
                        let __t24: i8 = 0i8;
                        let __t25: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t20),
                                    rt::sx(__t21),
                                    rt::sx(__t22),
                                    rt::sx(__t23),
                                    __t24 as i64 as u64,
                                    __t25 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 1u32) != 0) {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 1u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                    let _ = {
                        let __t26: u32 = (0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mDir */;
                        let __t27: u32 = 0x4a1390u32;
                        (m.call(0x127870, &[rt::sx(__t26), rt::sx(__t27)], &[]).0 as u32)
                    };
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t28: u32 = this;
                            let __t29: i32 = 31i32;
                            save_sub00_342a00__saveload_mess_set(m, __t28, __t29)
                        };
                    } else {
                        {
                            let __t30: u32 = this;
                            let __t31: i32 = 32i32;
                            save_sub00_342a00__saveload_mess_set(m, __t30, __t31)
                        };
                    }
                    {
                        let __t32: u32 = 0x4000400u32;
                        let __t33: u32 = (this as u32);
                        let __t34: u32 = 0x0u32;
                        let __t35: u32 = 0u32;
                        let __t36: i8 = 0i8;
                        let __t37: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                    rt::sx(__t34),
                                    rt::sx(__t35),
                                    __t36 as i64 as u64,
                                    __t37 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                } else {
                    if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 2u32) != 0) {
                        {
                            let __t38 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                            {
                                let __a = __t38;
                                let __v = ((m.r_u8(__t38) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        {
                            let __t39: u32 = 0x6000400u32;
                            let __t40: u32 = (this as u32);
                            let __t41: u32 = 0x0u32;
                            let __t42: u32 = 0u32;
                            let __t43: i8 = 0i8;
                            let __t44: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t39),
                                        rt::sx(__t40),
                                        rt::sx(__t41),
                                        rt::sx(__t42),
                                        __t43 as i64 as u64,
                                        __t44 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
            }
            _ => {}
        }
    }
}

fn save_sub00_342a00__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    if (no == 31i32) {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 70i16);
    } else {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    }
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

fn save_sub00_342a00__mem_clear(m: &mut Mem<'_>, mut p: u32, mut size: u32) {
    let mut i: i32 = 0i32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        m.w_i8(
            {
                let __t1: u32 = p;
                p = p.wrapping_add(1);
                __t1
            },
            0i8,
        );
        i = i.wrapping_add(1i32);
    }
}

pub(super) fn run_342a00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        save_sub00_342a00_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_status) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_top_file_no) == 0x5d);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mPad_trg) == 0x24);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::load_sub02` at `0x343790` (728 bytes), from `c_saveload/343790_load_sub02.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn load_sub02_343790(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    load_sub02_343790_body(&mut m, this)
}

fn load_sub02_343790_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t2: u32 = 0x4f0830u32;
                        let __t3: i16 = 41i16;
                        let __t4: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t5: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[rt::sx(__t2), __t3 as i64 as u64, __t4 as u64, rt::sx(__t5)],
                            &[],
                        )
                        .0 as i32)
                    };
                } else {
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t6: u32 = 0x4f0830u32;
                        let __t7: i16 = 42i16;
                        let __t8: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t9: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[rt::sx(__t6), __t7 as i64 as u64, __t8 as u64, rt::sx(__t9)],
                            &[],
                        )
                        .0 as i32)
                    };
                }
                m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 3i16);
            }
            1i32 => {
                if ({
                    let __t10: u32 = this;
                    (m.call(0x33e260, &[rt::sx(__t10)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t11 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t11;
                            let __v = ((m.r_u8(__t11) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t12 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t12;
                            let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0x84 /* classSAVELOAD::mSystem */),
                            0x55b930u32,
                        );
                        copy_saveload_system(m, __d, __s);
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0xca8 /* classSAVELOAD::mSave */),
                            0x55c360u32,
                        );
                        m.copy(__d, __s, 0x1380);
                    }
                    {
                        let __t13: u32 = this;
                        {
                            let _ = m.call(0x33d080, &[rt::sx(__t13)], &[]);
                        }
                    };
                    {
                        let __t14: u32 = 0x551c00u32;
                        let __t15: u32 = this.wrapping_add(0xca8 /* classSAVELOAD::mSave */);
                        let __t16: i32 = 0x1360i32;
                        {
                            let _ = m.call(
                                0x125ba0,
                                &[rt::sx(__t14), rt::sx(__t15), __t16 as i64 as u64],
                                &[],
                            );
                        }
                    };
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t17: u32 = 0x4f0830u32;
                        let __t18: i16 = 43i16;
                        let __t19: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t20: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[
                                rt::sx(__t17),
                                __t18 as i64 as u64,
                                __t19 as u64,
                                rt::sx(__t20),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    {
                        let __t21: u32 = 0x12000400u32;
                        let __t22: u32 = (this as u32);
                        let __t23: u32 = 0x0u32;
                        let __t24: u32 = 0u32;
                        let __t25: i8 = 0i8;
                        let __t26: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t21),
                                    rt::sx(__t22),
                                    rt::sx(__t23),
                                    rt::sx(__t24),
                                    __t25 as i64 as u64,
                                    __t26 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
                    m.w_u8(
                        this.wrapping_add(off!(classSAVELOAD, mAccess_complite)),
                        1u8,
                    );
                }
            }
            3i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t27 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                        {
                            let __a = __t27;
                            let __v = ((m.r_u8(__t27) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mExit_flag)), 1i16);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn run_343790(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        load_sub02_343790_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mAccess_complite) == 0x4b);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mExit_flag) == 0x1a);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mProcess_id) == 0x12);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::load_sub01` at `0x343a70` (1532 bytes), from `c_saveload/343a70_load_sub01.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn load_sub01_343a70(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    load_sub01_343a70_body(&mut m, this)
}

fn load_sub01_343a70_body(m: &mut Mem<'_>, this: u32) {
    let mut pIdx: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut on_data: u32 = 0u32;
    let mut i_2: i32 = 0i32;
    pIdx = (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(
        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x200),
    );
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                m.w_i8(
                    this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)),
                    0i8,
                );
                if (({
                    let __t1: u32 = 0x4be5b0u32;
                    let __t2: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t3: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t1), __t2 as i64 as u64, __t3 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t4: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t4)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t5 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t5;
                            let __v = ((m.r_u8(__t5) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            1i32 => {
                if (({
                    let __t6: u32 = 0x4be5b0u32;
                    let __t7: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t8: i32 = 0i32;
                    (m.call(
                        0x137c00,
                        &[rt::sx(__t6), __t7 as i64 as u64, __t8 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                    && ({
                        let __t9: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t9)], &[]).0 as i32)
                    } >= 0i32))
                {
                    {
                        let __t10 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t10;
                            let __v = ((m.r_u8(__t10) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if (!({
                    let __t11: u32 = 0x4be5b0u32;
                    let __t12: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t13: i32 = 0i32;
                    (m.call(
                        0x137d90,
                        &[rt::sx(__t11), __t12 as i64 as u64, __t13 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                    && ({
                        let __t14: u32 = this;
                        (m.call(0x33f360, &[rt::sx(__t14)], &[]).0 as i32)
                    } >= 0i32))
                {
                    if (({
                        let __t15: u32 = 0x4be5b0u32;
                        let __t16: i32 =
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                        let __t17: u32 = 0x4a1330u32;
                        (m.call(
                            0x1379a0,
                            &[rt::sx(__t15), __t16 as i64 as u64, rt::sx(__t17)],
                            &[],
                        )
                        .0 as i32)
                    } < 0i32)
                        || ({
                            let __t18: u32 = 0x4be5b0u32;
                            let __t19: i32 =
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                            let __t20: u32 = 0x4a1410u32;
                            (m.call(
                                0x1379a0,
                                &[rt::sx(__t18), __t19 as i64 as u64, rt::sx(__t20)],
                                &[],
                            )
                            .0 as i32)
                        } < 0i32))
                    {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 4i16);
                    } else {
                        {
                            let __t21 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                            {
                                let __a = __t21;
                                let __v = ((m.r_u8(__t21) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
            }
            3i32 => {
                if ({
                    let __t22: u32 = this;
                    (m.call(0x33e930, &[rt::sx(__t22)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t23 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t23;
                            let __v = ((m.r_u8(__t23) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                }
            }
            4i32 => {
                if ({
                    let __t24: u32 = this;
                    (m.call(0x33e5e0, &[rt::sx(__t24)], &[]).0 as i32)
                } != 0)
                {
                    on_data = 0u32;
                    {
                        let (__d, __s) = (
                            (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32)
                                    .wrapping_mul(0x200),
                            ),
                            0x55c160u32,
                        );
                        m.copy(__d, __s, 0x200);
                    }
                    i = 0i32;
                    'l1: loop {
                        m.step();
                        if !(i < 10i32) {
                            break;
                        }
                        if ((on_data == 0u32)
                            && (m.r_u8(pIdx.wrapping_add((i.wrapping_mul(48i32) as u32))) != 0))
                        {
                            m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), (i as i8));
                        }
                        on_data = (((on_data
                            | (m.r_u8(pIdx.wrapping_add((i.wrapping_mul(48i32) as u32))) as u32))
                            as u16) as u32);
                        i = i.wrapping_add(1i32);
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                        .wrapping_sub(
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)))
                                as i32),
                        )
                        > 3i32)
                    {
                        {
                            let __a = this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no));
                            let __v = ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)))
                                as i32)
                                .wrapping_sub(3i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    if (on_data == 0u32) {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 1u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mErr_no)), 4i16);
                    } else {
                        {
                            let __t25 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                            {
                                let __a = __t25;
                                let __v = ((m.r_u8(__t25) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
            }
            5i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t26 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t26;
                            let __v = ((m.r_u8(__t26) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 2u8);
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t27: u32 = 0x4f0830u32;
                        let __t28: i16 = 39i16;
                        let __t29: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t30: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[
                                rt::sx(__t27),
                                __t28 as i64 as u64,
                                __t29 as u64,
                                rt::sx(__t30),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
            }
            6i32 => {
                if ({
                    let __a = (0x4be5b0u32.wrapping_add(0x288 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mState */;
                    m.r_i32(__a)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                if (((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_rep))) & 32u32) != 0)
                    && (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) != 0))
                {
                    i_2 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                        .wrapping_sub(1i32);
                    'l1: loop {
                        m.step();
                        if !(i_2 >= 0i32) {
                            break;
                        }
                        if (((((m.r_u8(pIdx.wrapping_add((i_2.wrapping_mul(48i32) as u32))) as i32)
                            != 0i32) as i32)
                            ^ 1i32)
                            == 0i32)
                        {
                            m.w_i8(
                                this.wrapping_add(off!(classSAVELOAD, mFile_no)),
                                (i_2 as i8),
                            );
                            if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                                < (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)))
                                    as i32))
                            {
                                {
                                    let __a =
                                        this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no));
                                    let __v =
                                        m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)));
                                    m.w_i8(__a, __v);
                                }
                            }
                            {
                                let __t31: u32 = 0x3000400u32;
                                let __t32: u32 = (this as u32);
                                let __t33: u32 = 0x0u32;
                                let __t34: u32 = 0u32;
                                let __t35: i8 = 0i8;
                                let __t36: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t31),
                                            rt::sx(__t32),
                                            rt::sx(__t33),
                                            rt::sx(__t34),
                                            __t35 as i64 as u64,
                                            __t36 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            break 'l1;
                        }
                        i_2 = i_2.wrapping_sub(1i32);
                    }
                }
                if (((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_rep))) & 16u32) != 0)
                    && ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32) < 9i32))
                {
                    i_2 = (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                        .wrapping_add(1i32);
                    'l1: loop {
                        m.step();
                        if !(i_2 < 10i32) {
                            break;
                        }
                        if (((((m.r_u8(pIdx.wrapping_add((i_2.wrapping_mul(48i32) as u32))) as i32)
                            != 0i32) as i32)
                            ^ 1i32)
                            == 0i32)
                        {
                            m.w_i8(
                                this.wrapping_add(off!(classSAVELOAD, mFile_no)),
                                (i_2 as i8),
                            );
                            if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no))) as i32)
                                .wrapping_sub(
                                    (m.r_i8(
                                        this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)),
                                    ) as i32),
                                )
                                > 3i32)
                            {
                                {
                                    let __a =
                                        this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no));
                                    let __v = ((m
                                        .r_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)))
                                        as i32)
                                        .wrapping_sub(3i32)
                                        as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                            {
                                let __t37: u32 = 0x3000400u32;
                                let __t38: u32 = (this as u32);
                                let __t39: u32 = 0x0u32;
                                let __t40: u32 = 0u32;
                                let __t41: i8 = 0i8;
                                let __t42: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t37),
                                            rt::sx(__t38),
                                            rt::sx(__t39),
                                            rt::sx(__t40),
                                            __t41 as i64 as u64,
                                            __t42 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            break 'l1;
                        }
                        i_2 = i_2.wrapping_add(1i32);
                    }
                }
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 1u32) != 0) {
                    {
                        let __t43 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t43;
                            let __v = ((m.r_u8(__t43) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
                    let _ = {
                        let __t44: u32 = 0x4f0830u32;
                        let __t45: i16 = 40i16;
                        let __t46: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            5i32
                        } else {
                            2i32
                        }) as u8);
                        let __t47: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[
                                rt::sx(__t44),
                                __t45 as i64 as u64,
                                __t46 as u64,
                                rt::sx(__t47),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    {
                        let __t48: u32 = 0x4000400u32;
                        let __t49: u32 = (this as u32);
                        let __t50: u32 = 0x0u32;
                        let __t51: u32 = 0u32;
                        let __t52: i8 = 0i8;
                        let __t53: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t48),
                                    rt::sx(__t49),
                                    rt::sx(__t50),
                                    rt::sx(__t51),
                                    __t52 as i64 as u64,
                                    __t53 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                } else {
                    if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 2u32) != 0) {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 3u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 0i16);
                        {
                            let __t54: u32 = 0x6000400u32;
                            let __t55: u32 = (this as u32);
                            let __t56: u32 = 0x0u32;
                            let __t57: u32 = 0u32;
                            let __t58: i8 = 0i8;
                            let __t59: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t54),
                                        rt::sx(__t55),
                                        rt::sx(__t56),
                                        rt::sx(__t57),
                                        __t58 as i64 as u64,
                                        __t59 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
            }
            7i32 => {
                if ({
                    let __a = (0x4be5b0u32.wrapping_add(0x288 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mState */;
                    m.r_i32(__a)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                's1: {
                    match (m.r_i16(0x4f0830u32.wrapping_add(0x4f0e /* classMESSAGE::mAnswer */))
                        as i32)
                    {
                        1i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 2u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                        }
                        2i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 1u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 5u8);
                            m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 0i16);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn run_343a70(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        load_sub01_343a70_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_status) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_top_file_no) == 0x5d);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_proc_flag) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mPad_rep) == 0x28);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mPad_trg) == 0x24);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::load_sub00` at `0x344070` (968 bytes), from `c_saveload/344070_load_sub00.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn load_sub00_344070(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    load_sub00_344070_body(&mut m, this)
}

fn load_sub00_344070_body(m: &mut Mem<'_>, this: u32) {
    let mut j: i32 = 0i32;
    let mut q: u32 = 0u32;
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i8(
                    this.wrapping_add(off!(classSAVELOAD, mDisp_top_file_no)),
                    0i8,
                );
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)), 0i8);
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 0u8);
                {
                    let __t2: u32 = this;
                    let __t3: i32 = 29i32;
                    load_sub00_344070__saveload_mess_set(m, __t2, __t3)
                };
            }
            1i32 => {
                if ({
                    let __t4: u32 = 0x4be5b0u32;
                    let __t5: i32 = 0i32;
                    let __t6: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                {
                    {
                        let __t7 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t7;
                            let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if ({
                    let __t8: u32 = 0x4be5b0u32;
                    let __t9: i32 = 1i32;
                    let __t10: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t8), __t9 as i64 as u64, __t10 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } <= 0i32)
                {
                    {
                        let __t11 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t11;
                            let __v = ((m.r_u8(__t11) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if (m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) != 0) {
                    break 's0;
                }
                {
                    let __t12 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t12;
                        let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_status)), 1u8);
                {
                    let __t13: u32 = this;
                    let __t14: i32 = 30i32;
                    load_sub00_344070__saveload_mess_set(m, __t13, __t14)
                };
                {
                    let __t15: u32 = this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */);
                    let __t16: u32 = 0x200u32;
                    load_sub00_344070__mem_clear(m, __t15, __t16)
                };
                {
                    q = (this.wrapping_add(0x8a8 /* classSAVELOAD::mIndex */)).wrapping_add(0x200);
                    j = 0i32;
                    'l1: loop {
                        m.step();
                        if !((j as u32) < 0x200u32) {
                            break;
                        }
                        m.w_i8(
                            {
                                let __t17: u32 = q;
                                q = q.wrapping_add(1);
                                __t17
                            },
                            0i8,
                        );
                        j = j.wrapping_add(1i32);
                    }
                }
            }
            4i32 => {
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 48u32) != 0) {
                    {
                        let __t18 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                        {
                            let __a = __t18;
                            let __v = ((m.r_i8(__t18) as i32).wrapping_add(1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t19 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                        {
                            let __a = __t19;
                            let __v = (((m.r_i8(__t19) as i32) & 1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    {
                        let __t20: u32 = 0x3000400u32;
                        let __t21: u32 = (this as u32);
                        let __t22: u32 = 0x0u32;
                        let __t23: u32 = 0u32;
                        let __t24: i8 = 0i8;
                        let __t25: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t20),
                                    rt::sx(__t21),
                                    rt::sx(__t22),
                                    rt::sx(__t23),
                                    __t24 as i64 as u64,
                                    __t25 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
                if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 1u32) != 0) {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 1u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    let _ = {
                        let __t26: u32 = (0x4be5b0u32.wrapping_add(0x238 /* classMEMCARD::mSlot */)).wrapping_add((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32).wrapping_mul(0x74)) /* MCD_SLOT::mDir */;
                        let __t27: u32 = 0x4a1390u32;
                        (m.call(0x127870, &[rt::sx(__t26), rt::sx(__t27)], &[]).0 as u32)
                    };
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t28: u32 = this;
                            let __t29: i32 = 31i32;
                            load_sub00_344070__saveload_mess_set(m, __t28, __t29)
                        };
                    } else {
                        {
                            let __t30: u32 = this;
                            let __t31: i32 = 32i32;
                            load_sub00_344070__saveload_mess_set(m, __t30, __t31)
                        };
                    }
                    {
                        let __t32: u32 = 0x4000400u32;
                        let __t33: u32 = (this as u32);
                        let __t34: u32 = 0x0u32;
                        let __t35: u32 = 0u32;
                        let __t36: i8 = 0i8;
                        let __t37: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                    rt::sx(__t34),
                                    rt::sx(__t35),
                                    __t36 as i64 as u64,
                                    __t37 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                } else {
                    if ((m.r_u32(this.wrapping_add(off!(classSAVELOAD, mPad_trg))) & 2u32) != 0) {
                        {
                            let __t38 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                            {
                                let __a = __t38;
                                let __v = ((m.r_u8(__t38) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mExit_flag)), (-1i16));
                        {
                            let __t39: u32 = 0x6000400u32;
                            let __t40: u32 = (this as u32);
                            let __t41: u32 = 0x0u32;
                            let __t42: u32 = 0u32;
                            let __t43: i8 = 0i8;
                            let __t44: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t39),
                                        rt::sx(__t40),
                                        rt::sx(__t41),
                                        rt::sx(__t42),
                                        __t43 as i64 as u64,
                                        __t44 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
            }
            _ => {}
        }
    }
}

fn load_sub00_344070__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    if (no == 31i32) {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 70i16);
    } else {
        m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    }
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

fn load_sub00_344070__mem_clear(m: &mut Mem<'_>, mut p: u32, mut size: u32) {
    let mut i: i32 = 0i32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i as u32) < size) {
            break;
        }
        m.w_i8(
            {
                let __t1: u32 = p;
                p = p.wrapping_add(1);
                __t1
            },
            0i8,
        );
        i = i.wrapping_add(1i32);
    }
}

pub(super) fn run_344070(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        load_sub00_344070_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_status) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_top_file_no) == 0x5d);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mExit_flag) == 0x1a);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mPad_trg) == 0x24);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::boot_sub01` at `0x344f90` (1456 bytes), from `c_saveload/344f90_boot_sub01.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn boot_sub01_344f90(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    boot_sub01_344f90_body(&mut m, this)
}

fn boot_sub01_344f90_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t1;
                            let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t2: u32 = this;
                            let __t3: i32 = 56i32;
                            boot_sub01_344f90__saveload_mess_set(m, __t2, __t3)
                        };
                    } else {
                        {
                            let __t4: u32 = this;
                            let __t5: i32 = 57i32;
                            boot_sub01_344f90__saveload_mess_set(m, __t4, __t5)
                        };
                    }
                }
            }
            1i32 => {
                if ({
                    let __t6: u32 = this;
                    (m.call(0x33e930, &[rt::sx(__t6)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t7 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t7;
                            let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                if ({
                    let __t8: u32 = this;
                    (m.call(0x33e5e0, &[rt::sx(__t8)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t9 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t9;
                            let __v = ((m.r_u8(__t9) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if ((m.r_i8(0x55b930u32.wrapping_add(0x802 /* SAVELOAD_SYSTEM::mFile_no */))
                    as i32)
                    < 0i32)
                {
                    {
                        let __t10 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t10;
                            let __v = ((m.r_u8(__t10) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                } else {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 6u8);
                    {
                        let __a = this.wrapping_add(off!(classSAVELOAD, mFile_no));
                        let __v = m.r_i8(
                            0x55b930u32.wrapping_add(0x802 /* SAVELOAD_SYSTEM::mFile_no */),
                        );
                        m.w_i8(__a, __v);
                    }
                }
            }
            4i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t11 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t11;
                            let __v = ((m.r_u8(__t11) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0x84 /* classSAVELOAD::mSystem */),
                            0x55b930u32,
                        );
                        copy_saveload_system(m, __d, __s);
                    }
                    {
                        let __t12: u32 = this;
                        {
                            let _ = m.call(0x33d080, &[rt::sx(__t12)], &[]);
                        }
                    };
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t13: u32 = this;
                            let __t14: i32 = 17i32;
                            boot_sub01_344f90__saveload_mess_set(m, __t13, __t14)
                        };
                    } else {
                        {
                            let __t15: u32 = this;
                            let __t16: i32 = 18i32;
                            boot_sub01_344f90__saveload_mess_set(m, __t15, __t16)
                        };
                    }
                    {
                        let __t17: u32 = 0x12000400u32;
                        let __t18: u32 = (this as u32);
                        let __t19: u32 = 0x0u32;
                        let __t20: u32 = 0u32;
                        let __t21: i8 = 0i8;
                        let __t22: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t17),
                                    rt::sx(__t18),
                                    rt::sx(__t19),
                                    rt::sx(__t20),
                                    __t21 as i64 as u64,
                                    __t22 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
            }
            5i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t23 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                        {
                            let __a = __t23;
                            let __v = ((m.r_u8(__t23) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                }
            }
            6i32 => {
                if ({
                    let __t24: u32 = this;
                    (m.call(0x33e260, &[rt::sx(__t24)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t25 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t25;
                            let __v = ((m.r_u8(__t25) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            7i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t26 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t26;
                            let __v = ((m.r_u8(__t26) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0x84 /* classSAVELOAD::mSystem */),
                            0x55b930u32,
                        );
                        copy_saveload_system(m, __d, __s);
                    }
                    {
                        let (__d, __s) = (
                            this.wrapping_add(0xca8 /* classSAVELOAD::mUser */),
                            0x55c360u32,
                        );
                        m.copy(__d, __s, 0x1380);
                    }
                    {
                        let (__d, __s) = (
                            (this.wrapping_add(0xca8 /* classSAVELOAD::mUser */))
                                .wrapping_add(0x1380),
                            this.wrapping_add(0xca8 /* classSAVELOAD::mUser */),
                        );
                        m.copy(__d, __s, 0x1380);
                    }
                    {
                        let __t27: u32 = this;
                        {
                            let _ = m.call(0x33d080, &[rt::sx(__t27)], &[]);
                        }
                    };
                    let _ = {
                        let __t28: u32 = 0x551c00u32;
                        let __t29: u32 = this.wrapping_add(0xca8 /* classSAVELOAD::mUser */);
                        let __t30: u32 = 0x1360u32;
                        (m.call(
                            0x125ba0,
                            &[rt::sx(__t28), rt::sx(__t29), rt::sx(__t30)],
                            &[],
                        )
                        .0 as u32)
                    };
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t31: u32 = this;
                            let __t32: i32 = 17i32;
                            boot_sub01_344f90__saveload_mess_set(m, __t31, __t32)
                        };
                    } else {
                        {
                            let __t33: u32 = this;
                            let __t34: i32 = 18i32;
                            boot_sub01_344f90__saveload_mess_set(m, __t33, __t34)
                        };
                    }
                    {
                        let __t35: u32 = 0x12000400u32;
                        let __t36: u32 = (this as u32);
                        let __t37: u32 = 0x0u32;
                        let __t38: u32 = 0u32;
                        let __t39: i8 = 0i8;
                        let __t40: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t35),
                                    rt::sx(__t36),
                                    rt::sx(__t37),
                                    rt::sx(__t38),
                                    __t39 as i64 as u64,
                                    __t40 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mProcess_id)), 0i16);
                    m.w_u8(
                        this.wrapping_add(off!(classSAVELOAD, mAccess_complite)),
                        1u8,
                    );
                    {
                        let __a = 0x4be2d8u32;
                        let __v = (((m.r_u8(0x4be2d8u32) as i32) | 3i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            8i32 => {
                if ((m.r_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer))) as i32) == 0i32) {
                    {
                        let __t41 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                        {
                            let __a = __t41;
                            let __v = ((m.r_u8(__t41) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_rno)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mExit_flag)), 1i16);
                }
            }
            _ => {}
        }
    }
}

fn boot_sub01_344f90__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_344f90(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        boot_sub01_344f90_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mAccess_complite) == 0x4b);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_rno) == 0x5);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mExit_flag) == 0x1a);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mProcess_id) == 0x12);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};

/// `classSAVELOAD::boot_sub00` at `0x345540` (1344 bytes), from `c_saveload/345540_boot_sub00.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn boot_sub00_345540(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    boot_sub00_345540_body(&mut m, this)
}

fn boot_sub00_345540_body(m: &mut Mem<'_>, this: u32) {
    let mut ret: i32 = 0i32;
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classSAVELOAD, mRno2))) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mFile_no)), 0i8);
                m.w_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)), 0i8);
                m.w_u8(
                    (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit))).wrapping_add(1),
                    0u8,
                );
                m.w_u8(this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)), 0u8);
                {
                    let __t2: u32 = this;
                    let __t3: i32 = 29i32;
                    boot_sub00_345540__saveload_mess_set(m, __t2, __t3)
                };
            }
            1i32 => {
                ret = {
                    let __t4: u32 = 0x4be5b0u32;
                    let __t5: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t6: i32 = 0i32;
                    (m.call(
                        0x1388a0,
                        &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                };
                if (ret > 0i32) {
                    break 's0;
                }
                if ((ret <= (-5i32))
                    || ({
                        let __t7: u32 = 0x4be5b0u32;
                        let __t8: i32 =
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                        boot_sub00_345540__memcard_get_status(m, __t7, __t8)
                    } != 2i32))
                {
                    {
                        let __t9 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                            .wrapping_add(
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as u32),
                            );
                        {
                            let __a = __t9;
                            let __v = (((m.r_u8(__t9) as i32) | 1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        {
                            let __t10 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                            {
                                let __a = __t10;
                                let __v = ((m.r_i8(__t10) as i32).wrapping_add(1i32) as i8);
                                m.w_i8(__a, __v);
                            }
                        }
                    } else {
                        let _ = {
                            let __t11: u32 = this;
                            (m.call(0x344dd0, &[rt::sx(__t11)], &[]).0 as i32)
                        };
                    }
                } else {
                    {
                        let __t12 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t12;
                            let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            2i32 => {
                ret = {
                    let __t13: u32 = 0x4be5b0u32;
                    let __t14: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t15: i32 = 0i32;
                    (m.call(
                        0x137c00,
                        &[rt::sx(__t13), __t14 as i64 as u64, __t15 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                };
                if (ret > 0i32) {
                    break 's0;
                }
                if (ret != 0i32) {
                    's1: {
                        match ret {
                            -2i32 => {
                                let __t16 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t16;
                                    let __v = (((m.r_u8(__t16) as i32) | 2i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            -4i32 => {
                                if ({
                                    let __t17: u32 = 0x4be5b0u32;
                                    let __t18: i32 = (m
                                        .r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                        as i32);
                                    boot_sub00_345540__memcard_get_free(m, __t17, __t18)
                                } < 166i32)
                                {
                                    {
                                        let __t19 = (this
                                            .wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                        .wrapping_add(
                                            (m.r_i8(
                                                this.wrapping_add(off!(classSAVELOAD, mSlot_no)),
                                            ) as u32),
                                        );
                                        {
                                            let __a = __t19;
                                            let __v = (((m.r_u8(__t19) as i32) | 16i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                } else {
                                    {
                                        let __t20 = (this
                                            .wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                        .wrapping_add(
                                            (m.r_i8(
                                                this.wrapping_add(off!(classSAVELOAD, mSlot_no)),
                                            ) as u32),
                                        );
                                        {
                                            let __a = __t20;
                                            let __v = (((m.r_u8(__t20) as i32) | 4i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                            }
                            -6i32 => {
                                let __t21 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t21;
                                    let __v = (((m.r_u8(__t21) as i32) | 8i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            _ => {
                                let __t22 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t22;
                                    let __v = (((m.r_u8(__t22) as i32) | 1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 1u8);
                        {
                            let __t23 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                            {
                                let __a = __t23;
                                let __v = ((m.r_i8(__t23) as i32).wrapping_add(1i32) as i8);
                                m.w_i8(__a, __v);
                            }
                        }
                    } else {
                        let _ = {
                            let __t24: u32 = this;
                            (m.call(0x344dd0, &[rt::sx(__t24)], &[]).0 as i32)
                        };
                    }
                } else {
                    {
                        let __t25 = this.wrapping_add(off!(classSAVELOAD, mRno2));
                        {
                            let __a = __t25;
                            let __v = ((m.r_u8(__t25) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if ({
                    let __t26: u32 = 0x4be5b0u32;
                    let __t27: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    let __t28: i32 = 0i32;
                    (m.call(
                        0x137d90,
                        &[rt::sx(__t26), __t27 as i64 as u64, __t28 as i64 as u64],
                        &[],
                    )
                    .0 as i32)
                } != 0)
                {
                    break 's0;
                }
                ret = {
                    let __t29: u32 = 0x4be5b0u32;
                    let __t30: i32 =
                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                    boot_sub00_345540__memcard_get_result(m, __t29, __t30)
                };
                if (ret < 0i32) {
                    's1: {
                        let __entry: usize = match ret {
                            -2i32 => 0,
                            -4i32 => 1,
                            -6i32 => 2,
                            -5i32 => 3,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            {
                                let __t31 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t31;
                                    let __v = (((m.r_u8(__t31) as i32) | 2i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            break 's1;
                        }
                        if __entry <= 1 {
                            if ({
                                let __t32: u32 = 0x4be5b0u32;
                                let __t33: i32 = (m
                                    .r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                    as i32);
                                boot_sub00_345540__memcard_get_free(m, __t32, __t33)
                            } < 166i32)
                            {
                                {
                                    let __t34 = (this
                                        .wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                    {
                                        let __a = __t34;
                                        let __v = (((m.r_u8(__t34) as i32) | 16i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            } else {
                                {
                                    let __t35 = (this
                                        .wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                    {
                                        let __a = __t35;
                                        let __v = (((m.r_u8(__t35) as i32) | 4i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            }
                        }
                        if __entry <= 2 {
                            {
                                let __t36 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t36;
                                    let __v = (((m.r_u8(__t36) as i32) | 8i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            break 's1;
                        }
                        if __entry <= 3 {
                            {
                                let __t37 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t37;
                                    let __v = (((m.r_u8(__t37) as i32) | 1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            break 's1;
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32) == 0i32) {
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 1u8);
                        {
                            let __t38 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                            {
                                let __a = __t38;
                                let __v = ((m.r_i8(__t38) as i32).wrapping_add(1i32) as i8);
                                m.w_i8(__a, __v);
                            }
                        }
                    } else {
                        let _ = {
                            let __t39: u32 = this;
                            (m.call(0x344dd0, &[rt::sx(__t39)], &[]).0 as i32)
                        };
                    }
                } else {
                    if (({
                        let __t40: u32 = 0x4be5b0u32;
                        let __t41: i32 =
                            (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                        let __t42: u32 = 0x4a1330u32;
                        (m.call(
                            0x1379a0,
                            &[rt::sx(__t40), __t41 as i64 as u64, rt::sx(__t42)],
                            &[],
                        )
                        .0 as i32)
                    } < 0i32)
                        || ({
                            let __t43: u32 = 0x4be5b0u32;
                            let __t44: i32 =
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                            let __t45: u32 = 0x4a1410u32;
                            (m.call(
                                0x1379a0,
                                &[rt::sx(__t43), __t44 as i64 as u64, rt::sx(__t45)],
                                &[],
                            )
                            .0 as i32)
                        } < 0i32))
                    {
                        if ({
                            let __t46: u32 = 0x4be5b0u32;
                            let __t47: i32 =
                                (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32);
                            boot_sub00_345540__memcard_get_free(m, __t46, __t47)
                        } < 166i32)
                        {
                            {
                                let __t48 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t48;
                                    let __v = (((m.r_u8(__t48) as i32) | 16i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        } else {
                            {
                                let __t49 = (this.wrapping_add(off!(classSAVELOAD, mBoot_err_bit)))
                                    .wrapping_add(
                                        (m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no)))
                                            as u32),
                                    );
                                {
                                    let __a = __t49;
                                    let __v = (((m.r_u8(__t49) as i32) | 4i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                        if ((m.r_i8(this.wrapping_add(off!(classSAVELOAD, mSlot_no))) as i32)
                            == 0i32)
                        {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 1u8);
                            {
                                let __t50 = this.wrapping_add(off!(classSAVELOAD, mSlot_no));
                                {
                                    let __a = __t50;
                                    let __v = ((m.r_i8(__t50) as i32).wrapping_add(1i32) as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                        } else {
                            let _ = {
                                let __t51: u32 = this;
                                (m.call(0x344dd0, &[rt::sx(__t51)], &[]).0 as i32)
                            };
                        }
                    } else {
                        {
                            let __t52 = this.wrapping_add(off!(classSAVELOAD, mRno1));
                            {
                                let __a = __t52;
                                let __v = ((m.r_u8(__t52) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_rno)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                        m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    }
                }
            }
            4i32 => {
                if ((m.r_i32(
                    (0x4be5b0u32.wrapping_add(0x228 /* classMEMCARD::mSlot */))
                        .wrapping_add(0x60 /* MCD_SLOT::mState */),
                ) > 0i32)
                    || (m.r_i32(
                        ((0x4be5b0u32.wrapping_add(0x228 /* classMEMCARD::mSlot */))
                            .wrapping_add(0x74))
                        .wrapping_add(0x60 /* MCD_SLOT::mState */),
                    ) > 0i32))
                {
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                    m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                    break 's0;
                }
                's1: {
                    match (m.r_i16(0x4f0830u32.wrapping_add(0x4f0e /* classMESSAGE::mAnswer */))
                        as i32)
                    {
                        1i32 => {
                            {
                                let __t53 = this.wrapping_add(off!(classSAVELOAD, mRno0));
                                {
                                    let __a = __t53;
                                    let __v = ((m.r_u8(__t53) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mDisp_rno)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno1)), 0u8);
                        }
                        2i32 => {
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mErr_proc_flag)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno3)), 0u8);
                            m.w_u8(this.wrapping_add(off!(classSAVELOAD, mRno2)), 0u8);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

fn boot_sub00_345540__memcard_get_status(m: &mut Mem<'_>, this: u32, mut no: i32) -> i32 {
    return m.r_i32(
        (this.wrapping_add(0x228 /* classMEMCARD::mSlot */))
            .wrapping_add((no as u32).wrapping_mul(0x74)), /* MCD_SLOT::mStatus */
    );
}

fn boot_sub00_345540__memcard_get_result(m: &mut Mem<'_>, this: u32, mut no: i32) -> i32 {
    return m.r_i32(
        ((this.wrapping_add(0x228 /* classMEMCARD::mSlot */))
            .wrapping_add((no as u32).wrapping_mul(0x74)))
        .wrapping_add(8 /* MCD_SLOT::mResult */),
    );
}

fn boot_sub00_345540__memcard_get_free(m: &mut Mem<'_>, this: u32, mut no: i32) -> i32 {
    return m.r_i32(
        ((this.wrapping_add(0x228 /* classMEMCARD::mSlot */))
            .wrapping_add((no as u32).wrapping_mul(0x74)))
        .wrapping_add(4 /* MCD_SLOT::mFree */),
    );
}

fn boot_sub00_345540__saveload_mess_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    m.w_i16(this.wrapping_add(off!(classSAVELOAD, mMsg_timer)), 100i16);
    let _ = {
        let __t1: u32 = 0x4f0830u32;
        let __t2: i16 = (no as i16);
        let __t3: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
            5i32
        } else {
            2i32
        }) as u8);
        let __t4: u32 = 0u32;
        (m.call(
            0x218760,
            &[rt::sx(__t1), __t2 as i64 as u64, __t3 as u64, rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_345540(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        boot_sub00_345540_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mBoot_err_bit) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mDisp_rno) == 0x5);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_proc_flag) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mErr_rno) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mFile_no) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mMsg_timer) == 0x16);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classSAVELOAD, mSlot_no) == 0x7);
};
