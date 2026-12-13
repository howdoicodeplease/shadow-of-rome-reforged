//! `c_character` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classCHARACTER::weapon_throw_spd_set` at `0x1b5b00` (956 bytes), from `c_character/1b5b00_weapon_throw_spd_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn weapon_throw_spd_set_1b5b00(g: &mut dyn Guest, this: u32, pObj: u32, pWep: u32, pSpd_y: u32, pSpd_z: u32) -> i32 {
    let mut m = Mem::new(g);
    weapon_throw_spd_set_1b5b00_body(&mut m, this, pObj, pWep, pSpd_y, pSpd_z)
}

fn weapon_throw_spd_set_1b5b00_body(m: &mut Mem<'_>, this: u32, mut pObj: u32, mut pWep: u32, mut pSpd_y: u32, mut pSpd_z: u32) -> i32 {
    let mut rate: Ps2F32 = Ps2F32::ZERO;
    let mut grav_y: Ps2F32 = Ps2F32::ZERO;
    let mut grav_z: Ps2F32 = Ps2F32::ZERO;
    let mut throw_y: Ps2F32 = Ps2F32::ZERO;
    let mut target_y: Ps2F32 = Ps2F32::ZERO;
    target_y = Ps2F32::from_bits(0x00000000) /* 0.0 */;
    if ((m.r_u64(pWep.wrapping_add(0x4e8 /* classWEAPON::mCondition */)) & 0x200000000000u64) != 0) {
        if ((m.r_i8(this.wrapping_add(off!(classCHARACTER, mArrow_flag))) as i32) > 0i32) {
            rate = Ps2F32::from_bits(0x42200000) /* 40.0 */;
            grav_y = Ps2F32::from_bits(0x3f4ccccd) /* 0.8 */;
            grav_z = Ps2F32::from_bits(0x00000000) /* 0.0 */;
            if ((pObj != 0) && ((m.r_u8(pObj.wrapping_add(1 /* classOBJ_MODEL::mType */)) as i32) < 4i32)) {
                target_y = ((Ps2F32::from_bits(0x40000000) /* 2.0 */ * ({ let __a = (((m.r_u32(pObj.wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */))).wrapping_add(({ let __a = ({ let __a = ({ let __a = 0x432c40u32.wrapping_add((m.r_u8(pObj.wrapping_add(8 /* classOBJ_MODEL::mRes_group */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add((m.r_u8(pObj.wrapping_add(9 /* classOBJ_MODEL::mRes_id */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add(0xb /* EM_RES_INFO::chest_jnt */); m.r_u8(__a) } as u32).wrapping_mul(0x40))).wrapping_add(0x30)).wrapping_add(4); m.r_f32(__a) } - m.r_f32(pObj.wrapping_add(0x94 /* classOBJ_MODEL::mPos_y */)))) / Ps2F32::from_bits(0x40400000) /* 3.0 */);
            }
            throw_y = (m.r_f32((pWep.wrapping_add(0x90 /* classWEAPON::mPos */)).wrapping_add(4)) - m.r_f32((this.wrapping_add(0x90 /* classCHARACTER::mPos */)).wrapping_add(4)));
        } else {
            return (-1i32);
        }
    } else {
        if ((m.r_u64(pWep.wrapping_add(0x4e8 /* classWEAPON::mCondition */)) & 0x400000000000u64) != 0) {
            rate = Ps2F32::from_bits(0x41c00000) /* 24.0 */;
            grav_y = Ps2F32::from_bits(0x3f4ccccd) /* 0.8 */;
            grav_z = Ps2F32::from_bits(0x00000000) /* 0.0 */;
            if ((pObj != 0) && ((m.r_u8(pObj.wrapping_add(1 /* classOBJ_MODEL::mType */)) as i32) < 4i32)) {
                target_y = (Ps2F32::from_bits(0x3f4ccccd) /* 0.8 */ * ({ let __a = (((m.r_u32(pObj.wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */))).wrapping_add(({ let __a = ({ let __a = ({ let __a = 0x432c40u32.wrapping_add((m.r_u8(pObj.wrapping_add(8 /* classOBJ_MODEL::mRes_group */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add((m.r_u8(pObj.wrapping_add(9 /* classOBJ_MODEL::mRes_id */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add(0xa /* EM_RES_INFO::neck_jnt */); m.r_u8(__a) } as u32).wrapping_mul(0x40))).wrapping_add(0x30)).wrapping_add(4); m.r_f32(__a) } - m.r_f32(pObj.wrapping_add(0x94 /* classOBJ_MODEL::mPos_y */))));
            }
            throw_y = (Ps2F32::from_bits(0x42700000) /* 60.0 */ + (m.r_f32((pWep.wrapping_add(0x90 /* classWEAPON::mPos */)).wrapping_add(4)) - m.r_f32((this.wrapping_add(0x90 /* classCHARACTER::mPos */)).wrapping_add(4))));
        } else {
            if !((m.r_u64(pWep.wrapping_add(0x4e8 /* classWEAPON::mCondition */)) & 0x8000u64) != 0) {
                return (-1i32);
            } else {
                's0: {
                    match (m.r_u64(pWep.wrapping_add(0x4e8 /* classWEAPON::mCondition */)) & 0xc00u64) {
                        0u64 => {
                            rate = Ps2F32::from_bits(0x42100000) /* 36.0 */;
                            grav_y = Ps2F32::from_bits(0x3f4ccccd) /* 0.8 */;
                            grav_z = Ps2F32::from_bits(0x3ecccccd) /* 0.4 */;
                            if ((pObj != 0) && ((m.r_u8(pObj.wrapping_add(1 /* classOBJ_MODEL::mType */)) as i32) < 4i32)) {
                                target_y = ({ let __a = (((m.r_u32(pObj.wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */))).wrapping_add(({ let __a = ({ let __a = ({ let __a = 0x432c40u32.wrapping_add((m.r_u8(pObj.wrapping_add(8 /* classOBJ_MODEL::mRes_group */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add((m.r_u8(pObj.wrapping_add(9 /* classOBJ_MODEL::mRes_id */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add(0xb /* EM_RES_INFO::chest_jnt */); m.r_u8(__a) } as u32).wrapping_mul(0x40))).wrapping_add(0x30)).wrapping_add(4); m.r_f32(__a) } - m.r_f32(pObj.wrapping_add(0x94 /* classOBJ_MODEL::mPos_y */)));
                            }
                        }
                        1024u64 => {
                            rate = Ps2F32::from_bits(0x41c00000) /* 24.0 */;
                            grav_y = Ps2F32::from_bits(0x3f4ccccd) /* 0.8 */;
                            grav_z = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                            if ((pObj != 0) && ((m.r_u8(pObj.wrapping_add(1 /* classOBJ_MODEL::mType */)) as i32) < 4i32)) {
                                target_y = ({ let __a = (((m.r_u32(pObj.wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */))).wrapping_add(({ let __a = ({ let __a = ({ let __a = 0x432c40u32.wrapping_add((m.r_u8(pObj.wrapping_add(8 /* classOBJ_MODEL::mRes_group */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add((m.r_u8(pObj.wrapping_add(9 /* classOBJ_MODEL::mRes_id */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add(0xb /* EM_RES_INFO::chest_jnt */); m.r_u8(__a) } as u32).wrapping_mul(0x40))).wrapping_add(0x30)).wrapping_add(4); m.r_f32(__a) } - m.r_f32(pObj.wrapping_add(0x94 /* classOBJ_MODEL::mPos_y */)));
                            }
                        }
                        2048u64 => {
                            rate = Ps2F32::from_bits(0x41900000) /* 18.0 */;
                            grav_y = Ps2F32::from_bits(0x3f4ccccd) /* 0.8 */;
                            grav_z = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                            if ((pObj != 0) && ((m.r_u8(pObj.wrapping_add(1 /* classOBJ_MODEL::mType */)) as i32) < 4i32)) {
                                target_y = ({ let __a = (((m.r_u32(pObj.wrapping_add(0xe0 /* classOBJ_MODEL::mpMtx */))).wrapping_add(({ let __a = ({ let __a = ({ let __a = 0x432c40u32.wrapping_add((m.r_u8(pObj.wrapping_add(8 /* classOBJ_MODEL::mRes_group */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add((m.r_u8(pObj.wrapping_add(9 /* classOBJ_MODEL::mRes_id */)) as u32).wrapping_mul(4)); m.r_u32(__a) }).wrapping_add(0xb /* EM_RES_INFO::chest_jnt */); m.r_u8(__a) } as u32).wrapping_mul(0x40))).wrapping_add(0x30)).wrapping_add(4); m.r_f32(__a) } - m.r_f32(pObj.wrapping_add(0x94 /* classOBJ_MODEL::mPos_y */)));
                            }
                        }
                        _ => {
                            return (-1i32);
                        }
                    }
                }
                {
                    throw_y = (((m.r_f32((this.wrapping_add(0x90 /* classCHARACTER::mPos */)).wrapping_add(8)) - m.r_f32((pWep.wrapping_add(0x90 /* classWEAPON::mPos */)).wrapping_add(8))).mul_add((m.r_f32((this.wrapping_add(0x90 /* classCHARACTER::mPos */)).wrapping_add(8)) - m.r_f32((pWep.wrapping_add(0x90 /* classWEAPON::mPos */)).wrapping_add(8))), ((m.r_f32(this.wrapping_add(0x90 /* classCHARACTER::mPos */)) - m.r_f32(pWep.wrapping_add(0x90 /* classWEAPON::mPos */))) * (m.r_f32(this.wrapping_add(0x90 /* classCHARACTER::mPos */)) - m.r_f32(pWep.wrapping_add(0x90 /* classWEAPON::mPos */)))))).sqrt()).mul_sub({
                        let __t2: i16 = ((m.r_i16(this.wrapping_add(0x50c /* classCHARACTER::mAng_x */)) as i32).wrapping_neg() as i16);
                        weapon_throw_spd_set_1b5b00__sin(m, __t2)
                    }, (m.r_f32((pWep.wrapping_add(0x90 /* classWEAPON::mPos */)).wrapping_add(4)) - m.r_f32((this.wrapping_add(0x90 /* classCHARACTER::mPos */)).wrapping_add(4))));
                }
                if throw_y.ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */) {
                    throw_y = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                }
            }
        }
    }
    return {
        let __t3: u32 = this;
        let __t4: u32 = pObj;
        let __t5: Ps2F32 = rate;
        let __t6: Ps2F32 = grav_y;
        let __t7: Ps2F32 = grav_z;
        let __t8: u32 = pSpd_y;
        let __t9: u32 = pSpd_z;
        let __t10: Ps2F32 = throw_y;
        let __t11: Ps2F32 = target_y;
        (m.call(0x1b54c0, &[rt::sx(__t3), rt::sx(__t4), rt::sx(__t8), rt::sx(__t9)], &[__t5, __t6, __t7, __t10, __t11]).0 as i32)
    };
}

fn weapon_throw_spd_set_1b5b00__sin(m: &mut Mem<'_>, mut a: i16) -> Ps2F32 {
    return m.r_f32(0x4232f0u32.wrapping_add((((a as i32) & 0xfffi32) as u32).wrapping_mul(4)));
}

pub(super) fn run_1b5b00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(weapon_throw_spd_set_1b5b00_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as u32, rt_arg(int, 2) as u32, rt_arg(int, 3) as u32, rt_arg(int, 4) as u32) as u32), Ps2F32::ZERO)
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classCHARACTER, mArrow_flag) == 0x4cc);
};


/// `classCHARACTER::com_damage_life_set` at `0x1b8890` (812 bytes), from `c_character/1b8890_com_damage_life_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn com_damage_life_set_1b8890(g: &mut dyn Guest, this: u32, attr: u64, dmg: i32) {
    let mut m = Mem::new(g);
    com_damage_life_set_1b8890_body(&mut m, this, attr, dmg)
}

fn com_damage_life_set_1b8890_body(m: &mut Mem<'_>, this: u32, mut attr: u64, mut dmg: i32) {
    let mut hit: i32 = 0i32;
    let mut pWep: u32 = 0u32;
    let mut type_: u8 = 0u8;
    hit = 0i32;
    if (dmg > 0i32) {
        if (({
            pWep = m.r_u32(this.wrapping_add(0x534 /* classCHARACTER::mp534 */));
            let __t1: u32 = pWep;
            __t1
        } as u32) != 0u32) {
            if ((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32) > 3i32) {
                if (({
                    let __t2: u32 = m.r_u32(this.wrapping_add(0xe0 /* classCHARACTER::mpMatrix */));
                    let __t3: i32 = (m.r_u16(this.wrapping_add(0x468 /* classCHARACTER::m468 */)) as i32);
                    (m.call(0x131ac0, &[rt::sx(__t2), __t3 as i64 as u64], &[]).0 as i32)
                } ^ 1i32) != 0) {
                    if (rt::rem_s32((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32), 3i32) == 0i32) {
                        hit = 1i32;
                    }
                } else {
                    if (rt::rem_s32((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32), 3i32) == 1i32) {
                        hit = 1i32;
                    }
                }
            }
            if ((!(hit != 0) && ((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32) == 8i32)) && ({
                let __t4: u32 = m.r_u32(this.wrapping_add(0xe0 /* classCHARACTER::mpMatrix */));
                let __t5: i32 = (m.r_u16(this.wrapping_add(0x468 /* classCHARACTER::m468 */)) as i32);
                let __t6: i32 = (m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32);
                (m.call(0x131930, &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64], &[]).0 as i32)
            } == 2i32)) {
                hit = 1i32;
            }
            if (hit != 0) {
                dmg = {
                    let __t7: u32 = this;
                    let __t8: u32 = pWep;
                    let __t9: u64 = attr;
                    let __t10: i32 = dmg;
                    (m.call(0x1b8640, &[rt::sx(__t7), rt::sx(__t8), __t9 as u64, __t10 as i64 as u64], &[]).0 as i32)
                };
                if ((m.r_i16(pWep.wrapping_add(off!(classWEAPON, mLife))) as i32) <= 0i32) {
                    {
                        let __t11 = this.wrapping_add(0x30 /* classCHARACTER::m30 */);
                        {
                            let __a = __t11;
                            let __v = (m.r_u64(__t11) | 0x20000000000u64);
                            m.w_u64(__a, __v);
                        }
                    }
                }
            }
        }
        if (!(hit != 0) && (({
            pWep = m.r_u32(this.wrapping_add(0x538 /* classCHARACTER::mp538 */));
            let __t12: u32 = pWep;
            __t12
        } as u32) != 0u32)) {
            if ((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32) > 3i32) {
                if (({
                    let __t13: u32 = m.r_u32(this.wrapping_add(0xe0 /* classCHARACTER::mpMatrix */));
                    let __t14: i32 = (m.r_u16(this.wrapping_add(0x468 /* classCHARACTER::m468 */)) as i32);
                    (m.call(0x131ac0, &[rt::sx(__t13), __t14 as i64 as u64], &[]).0 as i32)
                } ^ 1i32) != 0) {
                    if (rt::rem_s32((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32), 3i32) == 1i32) {
                        hit = 1i32;
                    }
                } else {
                    if (rt::rem_s32((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32), 3i32) == 0i32) {
                        hit = 1i32;
                    }
                }
            }
            if ((!(hit != 0) && ((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32) == 8i32)) && ({
                let __t15: u32 = m.r_u32(this.wrapping_add(0xe0 /* classCHARACTER::mpMatrix */));
                let __t16: i32 = (m.r_u16(this.wrapping_add(0x468 /* classCHARACTER::m468 */)) as i32);
                let __t17: i32 = (m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32);
                (m.call(0x131930, &[rt::sx(__t15), __t16 as i64 as u64, __t17 as i64 as u64], &[]).0 as i32)
            } == 3i32)) {
                hit = 1i32;
            }
            if (hit != 0) {
                dmg = {
                    let __t18: u32 = this;
                    let __t19: u32 = pWep;
                    let __t20: u64 = attr;
                    let __t21: i32 = dmg;
                    (m.call(0x1b8640, &[rt::sx(__t18), rt::sx(__t19), __t20 as u64, __t21 as i64 as u64], &[]).0 as i32)
                };
                if ((m.r_i16(pWep.wrapping_add(off!(classWEAPON, mLife))) as i32) <= 0i32) {
                    {
                        let __t22 = this.wrapping_add(0x30 /* classCHARACTER::m30 */);
                        {
                            let __a = __t22;
                            let __v = (m.r_u64(__t22) | 0x20000000000u64);
                            m.w_u64(__a, __v);
                        }
                    }
                }
            }
        }
        if (((!(hit != 0) && (({
            pWep = m.r_u32(this.wrapping_add(0x544 /* classCHARACTER::mp544 */));
            let __t23: u32 = pWep;
            __t23
        } as u32) != 0u32)) && ((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32) >= 7i32)) && ((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32) < 10i32)) {
            dmg = {
                let __t24: u32 = this;
                let __t25: u32 = pWep;
                let __t26: u64 = attr;
                let __t27: i32 = dmg;
                (m.call(0x1b8640, &[rt::sx(__t24), rt::sx(__t25), __t26 as u64, __t27 as i64 as u64], &[]).0 as i32)
            };
            hit = 1i32;
            if ((m.r_i16(pWep.wrapping_add(off!(classWEAPON, mLife))) as i32) <= 0i32) {
                {
                    let __t28 = this.wrapping_add(0x30 /* classCHARACTER::m30 */);
                    {
                        let __a = __t28;
                        let __v = (m.r_u64(__t28) | 0x10000000000u64);
                        m.w_u64(__a, __v);
                    }
                }
                if !(m.r_u8(this.wrapping_add(1 /* classCHARACTER::m1 */)) != 0) {
                    {
                        let __t29: u32 = 0x551c00u32;
                        let __t30: i32 = 32i32;
                        let __t31: i32 = 1i32;
                        {
                        let _ = m.call(0x2f1520, &[rt::sx(__t29), __t30 as i64 as u64, __t31 as i64 as u64], &[]);
                    }
                    };
                }
            }
        }
        if ((!(hit != 0) && (({
            pWep = m.r_u32(this.wrapping_add(0x548 /* classCHARACTER::mp548 */));
            let __t32: u32 = pWep;
            __t32
        } as u32) != 0u32)) && ((m.r_u8(this.wrapping_add(0x46e /* classCHARACTER::m46e */)) as i32) > 0i32)) {
            dmg = {
                let __t33: u32 = this;
                let __t34: u32 = pWep;
                let __t35: u64 = attr;
                let __t36: i32 = dmg;
                (m.call(0x1b8640, &[rt::sx(__t33), rt::sx(__t34), __t35 as u64, __t36 as i64 as u64], &[]).0 as i32)
            };
            if ((m.r_i16(pWep.wrapping_add(off!(classWEAPON, mLife))) as i32) <= 0i32) {
                {
                    let __t37 = this.wrapping_add(0x30 /* classCHARACTER::m30 */);
                    {
                        let __a = __t37;
                        let __v = (m.r_u64(__t37) | 0x20000000000u64);
                        m.w_u64(__a, __v);
                    }
                }
            }
        }
    }
    {
        let __t38: u32 = this;
        let __t39: i32 = dmg;
        {
        let _ = m.call(0x1b8bc0, &[rt::sx(__t38), __t39 as i64 as u64], &[]);
    }
    };
}

pub(super) fn run_1b8890(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        com_damage_life_set_1b8890_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as u64, rt_arg(int, 2) as i32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classWEAPON, mLife) == 0x382);
};

