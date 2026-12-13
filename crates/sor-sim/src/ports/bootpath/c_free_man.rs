//! `c_free_man` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classFREE_MAN::background_load_main` at `0x2efbe0` (468 bytes), from `c_free_man/2efbe0_background_load_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn background_load_main_2efbe0(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    background_load_main_2efbe0_body(&mut m, this)
}

fn background_load_main_2efbe0_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut cnt: i32 = 0i32;
    let mut str: u32 = 0u32;
    let mut file_id: u32 = 0u32;
    let mut __pc = 0u32;
    'f: loop {
        m.step();
        match __pc {
            0 => {
                ret = 0i32;
                str = m.r_u32(0x4be2d0u32);
                if (m.r_u16(this.wrapping_add(off!(classFREE_MAN, mBackground_req_cnt))) != 0) {
                    file_id = ({ let __a = (this.wrapping_add(off!(classFREE_MAN, mBackground_req))).wrapping_add(((m.r_u16(this.wrapping_add(off!(classFREE_MAN, mBackground_req_cnt))) as i32).wrapping_sub(1i32) as u32).wrapping_mul(2)); m.r_u16(__a) } as u32);
                    ret = 1i32;
                    if (({ let __a = (this.wrapping_add(off!(classFREE_MAN, mBackground_status))).wrapping_add(((m.r_u16(this.wrapping_add(off!(classFREE_MAN, mBackground_req_cnt))) as i32).wrapping_sub(1i32) as u32)); m.r_u8(__a) } as i32) == 0i32) {
                        {
                            let __a = (this.wrapping_add(off!(classFREE_MAN, mBackground_status))).wrapping_add(((m.r_u16(this.wrapping_add(off!(classFREE_MAN, mBackground_req_cnt))) as i32).wrapping_sub(1i32) as u32));
                            let __v = 1u8;
                            m.w_u8(__a, __v);
                        }
                        if ({
                            let __t1: u32 = this;
                            let __t2: u32 = m.r_u32(0x4ecd44u32);
                            let __t3: u32 = file_id;
                            let __t4: u16 = 0u16;
                            let __t5: u16 = (ret as u16);
                            (m.call(0x2f05d0, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), __t4 as u64, __t5 as u64], &[]).0 as i32)
                        } > 0i32) {
                            cnt = 0i32;
                            'l0: loop {
                                m.step();
                                if !((cnt < (m.r_u8(this.wrapping_add(off!(classFREE_MAN, mStack_cnt))) as i32))) {
                                    break;
                                }
                                if (file_id == (m.r_i32(((this.wrapping_add(off!(classFREE_MAN, mStack))).wrapping_add((cnt as u32).wrapping_mul(0x10))).wrapping_add(off!(FREE_MAN_STACK, file_id))) as u32)) {
                                    break 'l0;
                                }
                                cnt = cnt.wrapping_add(1i32);
                            }
                            if ((m.r_u8(0x524660u32) as i32) == 3i32) {
                                let _ = {
                                    let __t6: u32 = 0x551380u32;
                                    let __t7: u32 = 0x4a0ae0u32;
                                    (m.call(0x127870, &[rt::sx(__t6), rt::sx(__t7)], &[]).0 as u32)
                                };
                                let _ = {
                                    let __t8: u32 = 0x551380u32;
                                    let __t9: u32 = m.r_u32(0x4283e0u32.wrapping_add(file_id.wrapping_mul(4)));
                                    (m.call(0x127468, &[rt::sx(__t8), rt::sx(__t9)], &[]).0 as u32)
                                };
                                let _ = {
                                    let __t10: u32 = str;
                                    let __t11: u32 = m.r_u32(((this.wrapping_add(off!(classFREE_MAN, mStack))).wrapping_add((cnt as u32).wrapping_mul(0x10))).wrapping_add(off!(FREE_MAN_STACK, adrs)));
                                    let __t12: u32 = 0x551380u32;
                                    (m.call(0x27e0f0, &[rt::sx(__t10), rt::sx(__t11), rt::sx(__t12)], &[]).0 as i32)
                                };
                            } else {
                                let _ = {
                                    let __t13: u32 = str;
                                    let __t14: u32 = m.r_u32(((this.wrapping_add(off!(classFREE_MAN, mStack))).wrapping_add((cnt as u32).wrapping_mul(0x10))).wrapping_add(off!(FREE_MAN_STACK, adrs)));
                                    let __t15: i32 = (file_id as i32);
                                    let __t16: u8 = 0u8;
                                    (m.call(0x27e0d0, &[rt::sx(__t13), rt::sx(__t14), __t15 as i64 as u64, __t16 as u64], &[]).0 as i32)
                                };
                            }
                            __pc = 1;
                            continue 'f;
                        }
                    } else {
                        if ((m.r_u8(str.wrapping_add(0xa /* CMS_BGM_STREAM::mBusy */)) as i32) != 0i32) {
                            __pc = 1;
                            continue 'f;
                        }
                        {
                            let __t17: u32 = this;
                            let __t18: u32 = file_id;
                            background_load_main_2efbe0__stat_set(m, __t17, __t18)
                        };
                    }
                    {
                        let __t19 = this.wrapping_add(off!(classFREE_MAN, mBackground_req_cnt));
                        {
                            let __a = __t19;
                            let __v = ((m.r_u16(__t19) as i32).wrapping_sub(1i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                    ret = (-1i32);
                }
                __pc = 1;
            }
            _ => {
                return ret;
            }
        }
    }
}

fn background_load_main_2efbe0__stat_set(m: &mut Mem<'_>, mut p: u32, mut file_id: u32) {
    let mut cnt: i32 = 0i32;
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !((cnt < (m.r_u8(p.wrapping_add(off!(classFREE_MAN, mStack_cnt))) as i32))) {
            break;
        }
        if (file_id == (m.r_i32(((p.wrapping_add(off!(classFREE_MAN, mStack))).wrapping_add((cnt as u32).wrapping_mul(0x10))).wrapping_add(off!(FREE_MAN_STACK, file_id))) as u32)) {
            if ((m.r_i8(((p.wrapping_add(off!(classFREE_MAN, mStack))).wrapping_add((cnt as u32).wrapping_mul(0x10))).wrapping_add(off!(FREE_MAN_STACK, status))) as i32) == 0i32) {
                m.w_i8(((p.wrapping_add(off!(classFREE_MAN, mStack))).wrapping_add((cnt as u32).wrapping_mul(0x10))).wrapping_add(off!(FREE_MAN_STACK, status)), 1i8);
            }
            break 'l0;
        }
        cnt = cnt.wrapping_add(1i32);
    }
}

pub(super) fn run_2efbe0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(background_load_main_2efbe0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32), Ps2F32::ZERO)
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::FREE_MAN_STACK, adrs) == 0x0);
    assert!(core::mem::offset_of!(sor_types::FREE_MAN_STACK, file_id) == 0x4);
    assert!(core::mem::offset_of!(sor_types::FREE_MAN_STACK, status) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classFREE_MAN, mBackground_req) == 0x21e);
    assert!(core::mem::offset_of!(sor_types::classFREE_MAN, mBackground_req_cnt) == 0x20c);
    assert!(core::mem::offset_of!(sor_types::classFREE_MAN, mBackground_status) == 0x20e);
    assert!(core::mem::offset_of!(sor_types::classFREE_MAN, mStack) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classFREE_MAN, mStack_cnt) == 0x200);
};

