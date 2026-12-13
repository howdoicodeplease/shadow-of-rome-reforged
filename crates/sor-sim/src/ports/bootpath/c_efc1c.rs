//! `c_efc1c` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classEFC1C::efc1c00_move` at `0x32ff00` (3600 bytes), from `c_efc1c/32ff00_efc1c00_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - double arithmetic: calls the soft-double runtime as the original does
/// - unsigned int to float conversion (sequence unverified)
pub fn efc1c00_move_32ff00(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    efc1c00_move_32ff00_body(&mut m, this)
}

fn efc1c00_move_32ff00_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x10);
    let mut pSys: u32 = 0u32;
    let mut pPckt: u32 = 0u32;
    let mut pTbl: u32 = 0u32;
    let mut pPf: u32 = 0u32;
    let mut result: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut j: i32 = 0i32;
    let mut s: i32 = 0i32;
    let mut imp: Ps2F32 = Ps2F32::ZERO;
    let mut psf: u32 = 0u32;
    let mut d: u64 = 0u64;
    result = ({
        let __t1: u32 = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0x90 /* classOBJ_MODEL::mPos */);
        let __t2: u32 = 0x70000000u32.wrapping_add(0x2ec /* EFC1C_SPR::water */);
        (m.call(0x18f970, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as i32)
    } as u32);
    if !(m.r_u8(this.wrapping_add(0x90 /* classEFC1C::mEnd_flag */)) != 0) {
        if (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */)) != 0) {
            if (((((({ let __a = m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */)) /* classOBJ_MODEL::mBe_flag */; m.r_u8(__a) } as i32) & 24i32) != 0) || (result == 0xffffffffu32)) || (({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(off!(classOBJ_MODEL, mEfc_flag)); m.r_u32(__a) } & (1i32.wrapping_shl(((m.r_u8(this.wrapping_add(0x94 /* classEFC1C::mBit */)) as i32).wrapping_add(4i32) as u32)) as u32)) != 0)) || !((m.r_u32(0x4e481cu32) & m.r_u32(this.wrapping_add(0xa4 /* classEFC1C::mMask */))) != 0)) {
                m.w_u8(this.wrapping_add(0x90 /* classEFC1C::mEnd_flag */), 1u8);
            }
        } else {
            m.w_u8(this.wrapping_add(0x90 /* classEFC1C::mEnd_flag */), 1u8);
        }
    }
    if ({
        {
            let __a = this.wrapping_add(off!(classEFC1C, mDist));
            let __v = ({ let __a = ((m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xa0 /* classOBJ_MODEL::mOld */)).wrapping_add(8); m.r_f32(__a) } - { let __a = ((m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(off!(classOBJ_MODEL, mBefore_adj_pos))).wrapping_add(8); m.r_f32(__a) }).mul_add(({ let __a = ((m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xa0 /* classOBJ_MODEL::mOld */)).wrapping_add(8); m.r_f32(__a) } - { let __a = ((m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(off!(classOBJ_MODEL, mBefore_adj_pos))).wrapping_add(8); m.r_f32(__a) }), (({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xa0 /* classOBJ_MODEL::mOld */); m.r_f32(__a) } - { let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(off!(classOBJ_MODEL, mBefore_adj_pos)); m.r_f32(__a) }) * ({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xa0 /* classOBJ_MODEL::mOld */); m.r_f32(__a) } - { let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(off!(classOBJ_MODEL, mBefore_adj_pos)); m.r_f32(__a) })));
            m.w_f32(__a, __v);
        }
        let __t3: Ps2F32 = m.r_f32(this.wrapping_add(off!(classEFC1C, mDist)));
        __t3
    }).ps2_lt(Ps2F32::from_bits(0x3f800000) /* 1.0 */) {
        result = 0u32;
    } else {
        if (m.r_f32(this.wrapping_add(off!(classEFC1C, mDist)))).ps2_lt(Ps2F32::from_bits(0x418b1c78) /* 17.3889 */) {
            s = 1i32;
        } else {
            s = 0i32;
        }
    }
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(0x2c /* classEFC1C::mRno0 */)) as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            if !({
                let __t4: u32 = this;
                let __t5: u8 = 4u8;
                let __t6: u16 = (m.r_u8(this.wrapping_add(0x91 /* classEFC1C::mSize */)) as u16);
                let __t7: u32 = 0u32;
                (m.call(0x1f98f0, &[rt::sx(__t4), __t5 as u64, __t6 as u64, rt::sx(__t7)], &[]).0 as u32)
            } != 0) {
                {
                    let __t8 = this.wrapping_add(0x10 /* classEFC1C::mStatus */);
                    {
                        let __a = __t8;
                        let __v = (((m.r_u16(__t8) as i32) | 0x8000i32) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                m.leave(fp);
                return;
            }
            m.w_u8(this.wrapping_add(0x2c /* classEFC1C::mRno0 */), 1u8);
        }
        if __entry <= 1 {
            if (m.r_u8(this.wrapping_add(0x90 /* classEFC1C::mEnd_flag */)) != 0) {
                m.w_u8(this.wrapping_add(0x2c /* classEFC1C::mRno0 */), 2u8);
                break 's0;
            }
            if (result != 1u32) {
                break 's0;
            }
            {
                let __t9 = this.wrapping_add(0x92 /* classEFC1C::mCnt */);
                {
                    let __a = __t9;
                    let __v = ((m.r_u8(__t9) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            result = 0u32;
            if !(({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(off!(classOBJ_MODEL, mEfc_flag)); m.r_u32(__a) } & (1i32.wrapping_shl((m.r_u8(this.wrapping_add(0x94 /* classEFC1C::mBit */)) as u32)) as u32)) != 0) {
                break 's0;
            }
            if (((m.r_u8(this.wrapping_add(0x92 /* classEFC1C::mCnt */)) as i32) & 1i32) != 0) {
                break 's0;
            }
            i = 0i32;
            'l1: loop {
                m.step();
                if !((({ let __a = (m.r_u32(this.wrapping_add(0x98 /* classEFC1C::mpTbl */))).wrapping_add((i as u32).wrapping_mul(4)) /* BODY_BURN_TBL::mJnt0 */; m.r_i8(__a) } as i32) != (-1i32))) {
                    break;
                }
                j = 0i32;
                'l2: loop {
                    m.step();
                    if !((j < 2i32)) {
                        break;
                    }
                    'c2: {
                        pTbl = (m.r_u32(this.wrapping_add(0x98 /* classEFC1C::mpTbl */))).wrapping_add((i as u32).wrapping_mul(4));
                        if !(({ let __a = ((({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */); m.r_u32(__a) }).wrapping_add((m.r_i8(pTbl /* BODY_BURN_TBL::mJnt0 */) as u32).wrapping_mul(0x40))).wrapping_add(0x30)).wrapping_add(4); m.r_f32(__a) }).ps2_lt({ let __a = ((({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */); m.r_u32(__a) }).wrapping_add((m.r_i8(pTbl.wrapping_add(1 /* BODY_BURN_TBL::mJnt1 */)) as u32).wrapping_mul(0x40))).wrapping_add(0x30)).wrapping_add(4); m.r_f32(__a) })) {
                            {
                                let __t10: u32 = 0x70000000u32 /* EFC1C_SPR::v0 */;
                                let __t11: u32 = (({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */); m.r_u32(__a) }).wrapping_add((m.r_i8(pTbl /* BODY_BURN_TBL::mJnt0 */) as u32).wrapping_mul(0x40))).wrapping_add(0x30);
                                efc1c00_move_32ff00__vu0copyvectormove(m, __t10, __t11)
                            };
                            {
                                let __t12: u32 = 0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */);
                                let __t13: u32 = (({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */); m.r_u32(__a) }).wrapping_add((m.r_i8(pTbl.wrapping_add(1 /* BODY_BURN_TBL::mJnt1 */)) as u32).wrapping_mul(0x40))).wrapping_add(0x30);
                                efc1c00_move_32ff00__vu0copyvectormove(m, __t12, __t13)
                            };
                        } else {
                            {
                                let __t14: u32 = 0x70000000u32 /* EFC1C_SPR::v0 */;
                                let __t15: u32 = (({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */); m.r_u32(__a) }).wrapping_add((m.r_i8(pTbl.wrapping_add(1 /* BODY_BURN_TBL::mJnt1 */)) as u32).wrapping_mul(0x40))).wrapping_add(0x30);
                                efc1c00_move_32ff00__vu0copyvectormove(m, __t14, __t15)
                            };
                            {
                                let __t16: u32 = 0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */);
                                let __t17: u32 = (({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */); m.r_u32(__a) }).wrapping_add((m.r_i8(pTbl /* BODY_BURN_TBL::mJnt0 */) as u32).wrapping_mul(0x40))).wrapping_add(0x30);
                                efc1c00_move_32ff00__vu0copyvectormove(m, __t16, __t17)
                            };
                        }
                        {
                            let __t18 = (0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */)).wrapping_add(4);
                            {
                                let __a = __t18;
                                let __v = (m.r_f32(__t18) - Ps2F32::from_bits(0x41200000) /* 10.0 */);
                                m.w_f32(__a, __v);
                            }
                        }
                        {
                            let __t19: u32 = 0x70000000u32.wrapping_add(0x20 /* EFC1C_SPR::v2 */);
                            let __t20: u32 = 0x70000000u32 /* EFC1C_SPR::v0 */;
                            let __t21: u32 = 0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */);
                            efc1c00_move_32ff00__vu0subvector(m, __t19, __t20, __t21)
                        };
                        {
                            let __a = 0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */);
                            let __v = (m.r_f32(0x70000000u32.wrapping_add(0x2ec /* EFC1C_SPR::water */)) - m.r_f32((0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */)).wrapping_add(4)));
                            m.w_f32(__a, __v);
                        }
                        if (m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */))).ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */) {
                            break 'c2;
                        }
                        {
                            let __a = 0x70000000u32.wrapping_add(0x2e8 /* EFC1C_SPR::f2 */);
                            let __v = (m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */)) / m.r_f32((0x70000000u32.wrapping_add(0x20 /* EFC1C_SPR::v2 */)).wrapping_add(4)));
                            m.w_f32(__a, __v);
                        }
                        if !((m.r_f32(0x70000000u32.wrapping_add(0x2e8 /* EFC1C_SPR::f2 */))).ps2_lt(Ps2F32::from_bits(0x3f800000) /* 1.0 */)) {
                            break 'c2;
                        }
                        {
                            let __t22: u32 = (fp + 0);
                            let __t23: u32 = 0x70000000u32.wrapping_add(0x20 /* EFC1C_SPR::v2 */);
                            let __t24: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e8 /* EFC1C_SPR::f2 */));
                            {
                            let _ = m.call(0x103268, &[rt::sx(__t22), rt::sx(__t23)], &[__t24]);
                        }
                        };
                        {
                            let __t25: u32 = 0x70000000u32 /* EFC1C_SPR::v0 */;
                            let __t26: u32 = 0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */);
                            let __t27: u32 = (fp + 0);
                            efc1c00_move_32ff00__vu0addvector(m, __t25, __t26, __t27)
                        };
                        result = 1u32;
                        if !({
                            pPckt = {
                                let __t28: u32 = m.r_u32(this.wrapping_add(0x38 /* classEFC1C::mpSys */));
                                (m.call(0x1ec620, &[rt::sx(__t28)], &[]).0 as u32)
                            };
                            let __t29: u32 = pPckt;
                            __t29
                        } != 0) {
                            break 'c2;
                        }
                        {
                            let __a = 0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */);
                            let __v = ({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0x90 /* classOBJ_MODEL::mPos */); m.r_f32(__a) } - { let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xa0 /* classOBJ_MODEL::mOld */); m.r_f32(__a) });
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = 0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */);
                            let __v = ({ let __a = ((m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0x90 /* classOBJ_MODEL::mPos */)).wrapping_add(8); m.r_f32(__a) } - { let __a = ((m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0xa0 /* classOBJ_MODEL::mOld */)).wrapping_add(8); m.r_f32(__a) });
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = 0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */);
                            let __v = ((Ps2F32::from_bits(0x4422f983) /* 651.8986 */ * {
                            let __t30: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */));
                            let __t31: Ps2F32 = m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */));
                            m.call(0x11f840, &[], &[__t30, __t31]).1
                        }).to_i32() as i16);
                            m.w_i16(__a, __v);
                        }
                        if ((!(({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0x20 /* classOBJ_MODEL::mCondition */); m.r_u64(__a) } & 1u64) != 0) || rt::ftrue(m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */)))) || rt::ftrue(m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */)))) {
                            {
                                let __a = 0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */);
                                let __v = (((m.r_i16(0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */)) as u32).wrapping_add(({
                                let __t32: u32 = 0x544840u32;
                                efc1c00_move_32ff00__rand_get(m, __t32)
                            } & 0x3ffu32))).wrapping_sub(0x200u32) as i16);
                                m.w_i16(__a, __v);
                            }
                        } else {
                            {
                                let __a = 0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */);
                                let __v = (({
                                let __t33: u32 = 0x544840u32;
                                efc1c00_move_32ff00__rand_get(m, __t33)
                            } & 0xfffu32) as i16);
                                m.w_i16(__a, __v);
                            }
                        }
                        {
                            let __a = 0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */);
                            let __v = {
                            let __t34: i32 = (m.r_u8(pTbl.wrapping_add(2 /* BODY_BURN_TBL::mSize */)) as i32);
                            efc1c00_move_32ff00__vu0inttofloat(m, __t34)
                        };
                            m.w_f32(__a, __v);
                        }
                        {
                            d = {
                                let __f = (m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */)) + ((Ps2F32::from_bits(0x3e800000) /* 0.25 */ * m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */))) * {
                                let __t35: u32 = 0x544840u32;
                                efc1c00_move_32ff00__rand_float(m, __t35)
                            }));
                                m.fptodp(__f)
                            };
                            {
                                let __a = 0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */);
                                let __v = {
                                let __d = {
                                let __x = d;
                                let __y = {
                                let __x = 0x3fc6666666666666u64 /* 0.175 */;
                                let __y = {
                                let __f = m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */));
                                m.fptodp(__f)
                            };
                                m.dp_mul(__x, __y)
                            };
                                m.dp_add(__x, __y)
                            };
                                m.dptofp(__d)
                            };
                                m.w_f32(__a, __v);
                            }
                        }
                        {
                            let __a = 0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */);
                            let __v = (m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */)) * {
                            let __t36: i16 = m.r_i16(0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */));
                            efc1c00_move_32ff00__sin(m, __t36)
                        });
                            m.w_f32(__a, __v);
                        }
                        m.w_f32((0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */)).wrapping_add(4), Ps2F32::from_bits(0x00000000) /* 0.0 */);
                        {
                            let __a = (0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */)).wrapping_add(8);
                            let __v = (m.r_f32(0x70000000u32.wrapping_add(0x2e4 /* EFC1C_SPR::f1 */)) * {
                            let __t37: i16 = m.r_i16(0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */));
                            efc1c00_move_32ff00__cos(m, __t37)
                        });
                            m.w_f32(__a, __v);
                        }
                        m.w_f32((0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */)).wrapping_add(0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
                        {
                            let __t38: u32 = pPckt.wrapping_add(0x20 /* EFC_PCKT_POLYGON::mPos */);
                            let __t39: u32 = 0x70000000u32 /* EFC1C_SPR::v0 */;
                            let __t40: u32 = 0x70000000u32.wrapping_add(0x10 /* EFC1C_SPR::v1 */);
                            efc1c00_move_32ff00__vu0addvector(m, __t38, __t39, __t40)
                        };
                        if (({ let __a = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(off!(classOBJ_MODEL, mEfc_flag)); m.r_u32(__a) } & (1i32.wrapping_shl((m.r_u8(this.wrapping_add(0x94 /* classEFC1C::mBit */)) as u32)) as u32)) != 0) {
                            {
                                let __a = 0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */);
                                let __v = (Ps2F32::from_bits(0x40800000) /* 4.0 */ * {
                                let __t41: u32 = 0x544840u32;
                                efc1c00_move_32ff00__rand_float(m, __t41)
                            });
                                m.w_f32(__a, __v);
                            }
                            {
                                let __a = (pPckt.wrapping_add(0x30 /* EFC_PCKT_POLYGON::mSpd */)).wrapping_add(4);
                                let __v = {
                                let __d = {
                                let __x = 0x4010000000000000u64 /* 4.0 */;
                                let __y = {
                                let __x = 0x3fe0000000000000u64 /* 0.5 */;
                                let __y = {
                                let __f = {
                                let __t42: u32 = 0x544840u32;
                                efc1c00_move_32ff00__rand_float(m, __t42)
                            };
                                m.fptodp(__f)
                            };
                                m.dp_sub(__x, __y)
                            };
                                m.dp_mul(__x, __y)
                            };
                                m.dptofp(__d)
                            };
                                m.w_f32(__a, __v);
                            }
                        } else {
                            m.w_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */), Ps2F32::from_bits(0x00000000) /* 0.0 */);
                            {
                                let __a = (pPckt.wrapping_add(0x30 /* EFC_PCKT_POLYGON::mSpd */)).wrapping_add(4);
                                let __v = {
                                let __d = {
                                let __x = 0x4008000000000000u64 /* 3.0 */;
                                let __y = {
                                let __x = 0x3fe0000000000000u64 /* 0.5 */;
                                let __y = {
                                let __f = {
                                let __t43: u32 = 0x544840u32;
                                efc1c00_move_32ff00__rand_float(m, __t43)
                            };
                                m.fptodp(__f)
                            };
                                m.dp_sub(__x, __y)
                            };
                                m.dp_mul(__x, __y)
                            };
                                m.dptofp(__d)
                            };
                                m.w_f32(__a, __v);
                            }
                        }
                        {
                            let __a = pPckt.wrapping_add(0x30 /* EFC_PCKT_POLYGON::mSpd */);
                            let __v = (m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */)) * {
                            let __t44: i16 = m.r_i16(0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */));
                            efc1c00_move_32ff00__sin(m, __t44)
                        });
                            m.w_f32(__a, __v);
                        }
                        {
                            let __a = (pPckt.wrapping_add(0x30 /* EFC_PCKT_POLYGON::mSpd */)).wrapping_add(8);
                            let __v = (m.r_f32(0x70000000u32.wrapping_add(0x2e0 /* EFC1C_SPR::f0 */)) * {
                            let __t45: i16 = m.r_i16(0x70000000u32.wrapping_add(0x280 /* EFC1C_SPR::dir */));
                            efc1c00_move_32ff00__cos(m, __t45)
                        });
                            m.w_f32(__a, __v);
                        }
                        pPf = pPckt.wrapping_add(8 /* EFC_PCKT_POLYGON::m8 */);
                        {
                            let __a = pPf /* EFC1C00_PCKT_FREE::m00 */;
                            let __v = (((Ps2F32::from_bits(0x3e333333) /* 0.175 */ * {
                            let __t46: i32 = (m.r_u8(pTbl.wrapping_add(3 /* BODY_BURN_TBL::mScale */)) as i32);
                            efc1c00_move_32ff00__vu0inttofloat(m, __t46)
                        }).to_i32() as i32).wrapping_shr((s as u32)) as u16);
                            m.w_u16(__a, __v);
                        }
                        {
                            let __a = pPf.wrapping_add(2 /* EFC1C00_PCKT_FREE::m02 */);
                            let __v = ((m.r_u8((this.wrapping_add(0x20 /* __anon_rec1::mCol */)).wrapping_add(3)) as i32).wrapping_shl(8u32) as u16);
                            m.w_u16(__a, __v);
                        }
                        {
                            let __a = pPf.wrapping_add(4 /* EFC1C00_PCKT_FREE::m04 */);
                            let __v = (rt::div_s32((m.r_u16(pPf.wrapping_add(2 /* EFC1C00_PCKT_FREE::m02 */)) as i32), 12i32) as u16);
                            m.w_u16(__a, __v);
                        }
                        {
                            let __a = pPckt.wrapping_add(6 /* EFC_PCKT_POLYGON::m6 */);
                            let __v = m.r_u8((this.wrapping_add(0x20 /* __anon_rec1::mCol */)).wrapping_add(3));
                            m.w_u8(__a, __v);
                        }
                        m.w_u8(pPckt.wrapping_add(0x12 /* EFC_PCKT_POLYGON::mType */), 1u8);
                        {
                            let __a = pPckt.wrapping_add(0x18 /* EFC_PCKT_POLYGON::mRgba */);
                            let __v = m.r_u32(this.wrapping_add(0x20 /* __anon_rec1::mRgba */));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = pPckt.wrapping_add(0x1c /* EFC_PCKT_POLYGON::mRot */);
                            let __v = (({
                            {
                                let __a = 0x4ec270u32;
                                let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                m.w_u32(__a, __v);
                            }
                            let __t47: u32 = m.r_u32(0x4ec270u32);
                            __t47
                        } & 0xffff0000u32) | (((m.r_u8(pTbl.wrapping_add(3 /* BODY_BURN_TBL::mScale */)) as i32).wrapping_shl(1u32)).wrapping_shr((s as u32)) as u32));
                            m.w_u32(__a, __v);
                        }
                        m.w_u8(pPckt.wrapping_add(0x10 /* EFC_PCKT_POLYGON::mFlag */), 1u8);
                        {
                            let __a = pPckt.wrapping_add(0x14 /* EFC_PCKT_POLYGON::mpSeq */);
                            let __v = (m.r_u32(this.wrapping_add(0x18 /* classEFC1C::mpEfd */))).wrapping_add(({ let __a = (m.r_u32(this.wrapping_add(0x18 /* classEFC1C::mpEfd */))).wrapping_add(((({
                            {
                                let __a = 0x4ec270u32;
                                let __v = ((((m.r_u32(0x4ec270u32)).wrapping_shl(1u32)).wrapping_add((m.r_u32(0x4ec270u32)).wrapping_shr(31u32))).wrapping_add(1u32) ^ 0x873ca9e5u32);
                                m.w_u32(__a, __v);
                            }
                            let __t48: u32 = m.r_u32(0x4ec270u32);
                            __t48
                        }).wrapping_shr(6u32) & 1u32).wrapping_add(3u32)).wrapping_mul(4)); m.r_u32(__a) }).wrapping_mul(4));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = pPckt.wrapping_add(0x11 /* EFC_PCKT_POLYGON::mWait */);
                            let __v = { let __a = (m.r_u32(pPckt.wrapping_add(0x14 /* EFC_PCKT_POLYGON::mpSeq */))).wrapping_add(2); m.r_u8(__a) };
                            m.w_u8(__a, __v);
                        }
                    }
                    j = j.wrapping_add(1i32);
                }
                i = i.wrapping_add(1i32);
            }
            break 's0;
        }
        if __entry <= 2 {
            break 's0;
        }
    }
    if (!((m.r_u32(0x4ea14cu32) & 1u32) != 0) && rt::ftrue(m.r_f32(this.wrapping_add(off!(classEFC1C, mDist))))) {
        if (({
            let __t49: u32 = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0x90 /* classOBJ_MODEL::mPos */);
            (m.call(0x18f910, &[rt::sx(__t49)], &[]).0 as i32)
        } != 0) || (result != 0)) {
            if ({
                psf = {
                    let __t50: u32 = 0x55f7d0u32;
                    let __t51: u32 = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0x90 /* classOBJ_MODEL::mPos */);
                    (m.call(0x361630, &[rt::sx(__t50), rt::sx(__t51)], &[]).0 as u32)
                };
                let __t52: u32 = psf;
                __t52
            } != 0) {
                if (Ps2F32::from_bits(0x43610000) /* 225.0 */).ps2_lt(m.r_f32(this.wrapping_add(off!(classEFC1C, mDist)))) {
                    m.w_f32(this.wrapping_add(off!(classEFC1C, mDist)), Ps2F32::from_bits(0x43610000) /* 225.0 */);
                }
                imp = ((-((m.r_f32(this.wrapping_add(off!(classEFC1C, mDist)))).sqrt())) / Ps2F32::from_bits(0x40000000) /* 2.0 */);
                if imp.ps2_lt(Ps2F32::from_bits(0xc0800000) /* -4.0 */) {
                    imp = Ps2F32::from_bits(0xc0800000) /* -4.0 */;
                }
                {
                    let __t53: u32 = psf;
                    let __t54: u32 = (m.r_u32(this.wrapping_add(0x40 /* classEFC1C::mpObj */))).wrapping_add(0x90 /* classOBJ_MODEL::mPos */);
                    let __t55: Ps2F32 = imp;
                    {
                    let _ = m.call(0x304610, &[rt::sx(__t53), rt::sx(__t54)], &[__t55]);
                }
                };
            }
        }
    }
    if (!({
        let __t56: u32 = m.r_u32(this.wrapping_add(0x38 /* classEFC1C::mpSys */));
        let __t57: u32 = 0x32fdf0u32;
        (m.call(0x1ed2e0, &[rt::sx(__t56), rt::sx(__t57)], &[]).0 as u32)
    } != 0) && (m.r_u8(this.wrapping_add(0x90 /* classEFC1C::mEnd_flag */)) != 0)) {
        {
            let __t58 = this.wrapping_add(0x10 /* classEFC1C::mStatus */);
            {
                let __a = __t58;
                let __v = (((m.r_u16(__t58) as i32) | 0x8000i32) as u16);
                m.w_u16(__a, __v);
            }
        }
        m.leave(fp);
        return;
    }
    m.leave(fp);
}

fn efc1c00_move_32ff00__rand_get(m: &mut Mem<'_>, mut pRnd: u32) -> u32 {
    let mut y: u32 = 0u32;
    if (m.r_u32(pRnd.wrapping_add(0x9c0 /* classRANDOM::mti */)) >= 0x270u32) {
        {
            let __t1: u32 = pRnd;
            {
            let _ = m.call(0x2b00e0, &[rt::sx(__t1)], &[]);
        }
        };
    }
    y = { let __a = (pRnd /* classRANDOM::mt */).wrapping_add(({
        let __t2 = pRnd.wrapping_add(0x9c0 /* classRANDOM::mti */);
        let __t3: u32 = m.r_u32(__t2);
        {
            let __a = __t2;
            let __v = (m.r_u32(__t2)).wrapping_add(1u32);
            m.w_u32(__a, __v);
        }
        __t3
    }).wrapping_mul(4)); m.r_u32(__a) };
    y = (y ^ y.wrapping_shr(11u32));
    y = (y ^ (y.wrapping_shl(7u32) & 0x9d2c5680u32));
    y = (y ^ (y.wrapping_shl(15u32) & 0xefc60000u32));
    y = (y ^ y.wrapping_shr(18u32));
    return y;
}

fn efc1c00_move_32ff00__rand_float(m: &mut Mem<'_>, mut pRnd: u32) -> Ps2F32 {
    let mut y: u32 = 0u32;
    if (m.r_u32(pRnd.wrapping_add(0x9c0 /* classRANDOM::mti */)) >= 0x270u32) {
        {
            let __t1: u32 = pRnd;
            {
            let _ = m.call(0x2b00e0, &[rt::sx(__t1)], &[]);
        }
        };
    }
    y = { let __a = (pRnd /* classRANDOM::mt */).wrapping_add(({
        let __t2 = pRnd.wrapping_add(0x9c0 /* classRANDOM::mti */);
        let __t3: u32 = m.r_u32(__t2);
        {
            let __a = __t2;
            let __v = (m.r_u32(__t2)).wrapping_add(1u32);
            m.w_u32(__a, __v);
        }
        __t3
    }).wrapping_mul(4)); m.r_u32(__a) };
    y = (y ^ y.wrapping_shr(11u32));
    y = (y ^ (y.wrapping_shl(7u32) & 0x9d2c5680u32));
    y = (y ^ (y.wrapping_shl(15u32) & 0xefc60000u32));
    y = (y ^ y.wrapping_shr(18u32));
    return (Ps2F32::from_bits(0x2f800000) /* 2.3283064e-10 */ * rt::f32_from_u32(y));
}

/// `Vu0SubVector`: retail inline assembly, ported in `vu0lib`.
fn efc1c00_move_32ff00__vu0subvector(m: &mut Mem<'_>, p0: u32, p1: u32, p2: u32) {
    crate::vu0lib::vu0_sub_vector(m, p0, p1, p2)
}

/// `Vu0IntToFloat`: retail inline assembly, ported in `vu0lib`.
fn efc1c00_move_32ff00__vu0inttofloat(m: &mut Mem<'_>, p0: i32) -> Ps2F32 {
    crate::vu0lib::vu0_int_to_float(m, p0)
}

/// `Vu0CopyVectorMove`: retail inline assembly, ported in `vu0lib`.
fn efc1c00_move_32ff00__vu0copyvectormove(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

/// `Vu0AddVector`: retail inline assembly, ported in `vu0lib`.
fn efc1c00_move_32ff00__vu0addvector(m: &mut Mem<'_>, p0: u32, p1: u32, p2: u32) {
    crate::vu0lib::vu0_add_vector(m, p0, p1, p2)
}

fn efc1c00_move_32ff00__sin(m: &mut Mem<'_>, mut a: i16) -> Ps2F32 {
    return m.r_f32(0x4232f0u32.wrapping_add((((a as i32) & 0xfffi32) as u32).wrapping_mul(4)));
}

fn efc1c00_move_32ff00__cos(m: &mut Mem<'_>, mut a: i16) -> Ps2F32 {
    return m.r_f32(0x4232f0u32.wrapping_add((((a as i32).wrapping_add(0x400i32) & 0xfffi32) as u32).wrapping_mul(4)));
}

pub(super) fn run_32ff00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        efc1c00_move_32ff00_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classEFC1C, mDist) == 0x9c);
    assert!(core::mem::offset_of!(sor_types::classOBJ_MODEL, mBefore_adj_pos) == 0x310);
    assert!(core::mem::offset_of!(sor_types::classOBJ_MODEL, mEfc_flag) == 0x320);
};

