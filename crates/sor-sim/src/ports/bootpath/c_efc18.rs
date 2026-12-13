//! `c_efc18` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classEFC18::efc1806_blood_stick` at `0x2f3f60` (884 bytes), from `c_efc18/2f3f60_efc1806_blood_stick.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn efc1806_blood_stick_2f3f60(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    efc1806_blood_stick_2f3f60_body(&mut m, this)
}

fn efc1806_blood_stick_2f3f60_body(m: &mut Mem<'_>, this: u32) {
    let mut v: u32 = 0u32;
    let mut sub: u32 = 0u32;
    let mut one: Ps2F32 = Ps2F32::ZERO;
    let mut scale: Ps2F32 = Ps2F32::ZERO;
    let mut k: i32 = 0i32;
    let mut f: Ps2F32 = Ps2F32::ZERO;
    let mut _sh24: i32 = 0i32;
    {
        scale = m.r_f32(0x4e4834u32);
        k = 0x100i32;
        f = {
            let __t1: i32 = k;
            efc1806_blood_stick_2f3f60__vu0inttofloat(m, __t1)
        };
        sub = (((f * scale).to_i32() as i32) as u32);
    }
    {
        let __t2: u32 = this.wrapping_add(0x60 /* classEFC18::mPos_old */);
        let __t3: u32 = this.wrapping_add(0x50 /* classEFC18::mPos */);
        efc1806_blood_stick_2f3f60__vu0copyvector(m, __t2, __t3)
    };
    's0: {
        match (m.r_u8(this.wrapping_add(0x2c /* classEFC18::mRno2 */)) as i32) {
            0i32 => {
                if (({
                    {
                        let __a = this.wrapping_add(0x38 /* classEFC18::mpVert */);
                        let __v = {
                        let __t4: u32 = 0x4bd6c0u32;
                        let __t5: u32 = 64u32;
                        let __t6: i32 = 16i32;
                        (m.call(0x12c6c0, &[rt::sx(__t4), rt::sx(__t5), __t6 as i64 as u64], &[]).0 as u32)
                    };
                        m.w_u32(__a, __v);
                    }
                    let __t7: u32 = m.r_u32(this.wrapping_add(0x38 /* classEFC18::mpVert */));
                    __t7
                } as u32) == 0u32) {
                    {
                        let __t8 = this.wrapping_add(0x10 /* classEFC18::mStatus */);
                        {
                            let __a = __t8;
                            let __v = (((m.r_u16(__t8) as i32) | 0x8000i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    return;
                }
                {
                    let __a = 0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mSize */);
                    let __v = (Ps2F32::from_bits(0x3db50481) /* 0.0883875 */ * {
                    let __t9: i32 = (m.r_u16(this.wrapping_add(0x24 /* classEFC18::mSize */)) as i32);
                    efc1806_blood_stick_2f3f60__vu0inttofloat(m, __t9)
                });
                    m.w_f32(__a, __v);
                }
                {
                    let __a = 0x70000000u32.wrapping_add(0x2e4 /* EFC_SPR_WORK::mNsize */);
                    let __v = (-(m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mSize */))));
                    m.w_f32(__a, __v);
                }
                {
                    let __t10: u32 = 0x70000000u32 /* EFC_SPR_WORK::mVert */;
                    let __t11: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC_SPR_WORK::mNsize */));
                    let __t12: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC_SPR_WORK::mNsize */));
                    let __t13: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    efc1806_blood_stick_2f3f60__vu0setvectorxyz1(m, __t10, __t11, __t12, __t13)
                };
                {
                    let __t14: u32 = (0x70000000u32 /* EFC_SPR_WORK::mVert */).wrapping_add(0x10);
                    let __t15: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mSize */));
                    let __t16: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC_SPR_WORK::mNsize */));
                    let __t17: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    efc1806_blood_stick_2f3f60__vu0setvectorxyz1(m, __t14, __t15, __t16, __t17)
                };
                {
                    let __t18: u32 = (0x70000000u32 /* EFC_SPR_WORK::mVert */).wrapping_add(0x20);
                    let __t19: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC_SPR_WORK::mNsize */));
                    let __t20: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mSize */));
                    let __t21: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    efc1806_blood_stick_2f3f60__vu0setvectorxyz1(m, __t18, __t19, __t20, __t21)
                };
                {
                    let __t22: u32 = (0x70000000u32 /* EFC_SPR_WORK::mVert */).wrapping_add(0x30);
                    let __t23: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mSize */));
                    let __t24: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mSize */));
                    let __t25: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    efc1806_blood_stick_2f3f60__vu0setvectorxyz1(m, __t22, __t23, __t24, __t25)
                };
                {
                    one = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                }
                m.w_f32(((0x70000000u32 /* EFC_SPR_WORK::mVert */).wrapping_add(0x30)).wrapping_add(0xc), one);
                m.w_f32(((0x70000000u32 /* EFC_SPR_WORK::mVert */).wrapping_add(0x20)).wrapping_add(0xc), one);
                m.w_f32(((0x70000000u32 /* EFC_SPR_WORK::mVert */).wrapping_add(0x10)).wrapping_add(0xc), one);
                m.w_f32((0x70000000u32 /* EFC_SPR_WORK::mVert */).wrapping_add(0xc), one);
                {
                    let __t26: u32 = 0x70000000u32.wrapping_add(0x200 /* EFC_SPR_WORK::mMat */);
                    let __t27: u32 = this.wrapping_add(0x48 /* classEFC18::mDirection */);
                    {
                    let _ = m.call(0x1333e0, &[rt::sx(__t26), rt::sx(__t27)], &[]);
                }
                };
                {
                    let __t28: u32 = (0x70000000u32.wrapping_add(0x200 /* EFC_SPR_WORK::mMat */)).wrapping_add(0x30);
                    let __t29: u32 = this.wrapping_add(0x50 /* classEFC18::mPos */);
                    efc1806_blood_stick_2f3f60__vu0copyvector(m, __t28, __t29)
                };
                v = m.r_u32(this.wrapping_add(0x38 /* classEFC18::mpVert */));
                m.w_i32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mCnt */), 4i32);
                'l1: while ({
                    let __t30 = 0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mCnt */);
                    let __t31: i32 = m.r_i32(__t30);
                    {
                        let __a = __t30;
                        let __v = (m.r_i32(__t30)).wrapping_sub(1i32);
                        m.w_i32(__a, __v);
                    }
                    __t31
                } != 0) {
                    m.step();
                    _sh24 = m.r_i32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mCnt */));
                    {
                        let __t32: u32 = v.wrapping_add((m.r_i32(0x70000000u32.wrapping_add(0x2e0 /* __anon_rec1::mCnt */)) as u32).wrapping_mul(0x10));
                        let __t33: u32 = 0x70000200u32;
                        let __t34: u32 = (0x70000000i32.wrapping_add(_sh24.wrapping_mul(16i32)) as u32);
                        {
                        let _ = m.call(0x103000, &[rt::sx(__t32), rt::sx(__t33), rt::sx(__t34)], &[]);
                    }
                    };
                }
                if ((m.r_u32(0x4e483cu32) & 32u32) != 0) {
                    {
                        let __t35 = this.wrapping_add(0x48 /* classEFC18::mDirection */);
                        {
                            let __a = __t35;
                            let __v = ((m.r_i16(__t35) as i32).wrapping_add(0x400i32) as i16);
                            m.w_i16(__a, __v);
                        }
                    }
                    let _ = {
                        let __t36: u32 = 0x55f960u32;
                        let __t37: u32 = this;
                        let __t38: u8 = 0u8;
                        (m.call(0x3854a0, &[rt::sx(__t36), rt::sx(__t37), __t38 as u64], &[]).0 as u8)
                    };
                    {
                        let __t39 = this.wrapping_add(0x10 /* classEFC18::mStatus */);
                        {
                            let __a = __t39;
                            let __v = (((m.r_u16(__t39) as i32) | 0x8000i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    break 's0;
                }
                m.w_u32(this.wrapping_add(0x90 /* classEFC18::mTimer */), 0x3c00u32);
                m.w_u8(this.wrapping_add(0x2c /* classEFC18::mRno2 */), 1u8);
            }
            1i32 => {
                if (m.r_u32(this.wrapping_add(0x90 /* classEFC18::mTimer */)) < sub) {
                    m.w_u8(this.wrapping_add(0x2c /* classEFC18::mRno2 */), 3u8);
                } else {
                    {
                        let __t40 = this.wrapping_add(0x90 /* classEFC18::mTimer */);
                        {
                            let __a = __t40;
                            let __v = (m.r_u32(__t40)).wrapping_sub(sub);
                            m.w_u32(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if (sub < m.r_u32(this.wrapping_add(0x94 /* classEFC18::mAlpha */))) {
                    {
                        let __t41 = this.wrapping_add(0x94 /* classEFC18::mAlpha */);
                        {
                            let __a = __t41;
                            let __v = (m.r_u32(__t41)).wrapping_sub(sub);
                            m.w_u32(__a, __v);
                        }
                    }
                } else {
                    m.w_u8(this.wrapping_add(0x2c /* classEFC18::mRno2 */), 4u8);
                }
            }
            4i32 => {
                {
                    let __t42 = this.wrapping_add(0x10 /* classEFC18::mStatus */);
                    {
                        let __a = __t42;
                        let __v = (((m.r_u16(__t42) as i32) | 0x8000i32) as u16);
                        m.w_u16(__a, __v);
                    }
                }
            }
            _ => {}
        }
    }
    {
        let __a = (this.wrapping_add(0x20 /* classEFC18::mCol */)).wrapping_add(3);
        let __v = ((m.r_u32(this.wrapping_add(0x94 /* classEFC18::mAlpha */))).wrapping_shr(8u32) as u8);
        m.w_u8(__a, __v);
    }
}

/// `Vu0SetVectorXYZ1`: retail inline assembly, ported in `vu0lib`.
fn efc1806_blood_stick_2f3f60__vu0setvectorxyz1(m: &mut Mem<'_>, p0: u32, p1: Ps2F32, p2: Ps2F32, p3: Ps2F32) {
    crate::vu0lib::vu0_set_vector_xyz1(m, p0, p1, p2, p3)
}

/// `Vu0IntToFloat`: retail inline assembly, ported in `vu0lib`.
fn efc1806_blood_stick_2f3f60__vu0inttofloat(m: &mut Mem<'_>, p0: i32) -> Ps2F32 {
    crate::vu0lib::vu0_int_to_float(m, p0)
}

/// `Vu0CopyVector`: retail inline assembly, ported in `vu0lib`.
fn efc1806_blood_stick_2f3f60__vu0copyvector(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

pub(super) fn run_2f3f60(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        efc1806_blood_stick_2f3f60_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

