//! Draft translations of `area107` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area107_prog` at `0x386df0` (720 bytes), from `area107/386df0_area107_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area107_prog_386df0(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area107_prog_386df0_body(&mut m, pArea, rno)
}

fn area107_prog_386df0_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let mut ret: i8 = 0i8;
    let mut scene: u8 = 0u8;
    if (rno == 0i32) {
        if ((m.r_i16(0x4be2e0u32) as i32) == 0i32) {
            {
                let __t1: u32 = 0x55f830u32;
                let __t2: u32 = 0x478640u32;
                let __t3: i32 = 1i32;
                {
                    let _ = m.call(
                        0x36e950,
                        &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                        &[],
                    );
                }
            };
        }
        if ((m.r_i16(0x4be2e0u32) as i32) == 2i32) {
            {
                let __t4: u32 = 0x55f830u32;
                let __t5: u32 = 0x478640u32;
                let __t6: i32 = 0i32;
                {
                    let _ = m.call(
                        0x36e950,
                        &[rt::sx(__t4), rt::sx(__t5), __t6 as i64 as u64],
                        &[],
                    );
                }
            };
            m.w_u8(0x4c8a58u32, 1u8);
        }
        m.w_i16(0x55f8f4u32, 0i16);
        m.w_u8(0x55f8e7u32, 0u8);
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                2i32 => {
                    scene = m.r_u8(0x552505u32);
                    if ((scene as i32) < 41i32) {
                        m.w_u8(0x552505u32, 41u8);
                        m.w_u8(0x552504u32, 3u8);
                        {
                            let __a = 0x552234u32;
                            let __v = (m.r_u32(0x552234u32) & 0xffefffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x552234u32;
                            let __v = (m.r_u32(0x552234u32) & 0xffdfffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x552234u32;
                            let __v = (m.r_u32(0x552234u32) & 0xffbfffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x552234u32;
                            let __v = (m.r_u32(0x552234u32) & 0xff7fffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x552234u32;
                            let __v = (m.r_u32(0x552234u32) & 0xfeffffffu32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x552234u32;
                            let __v = (m.r_u32(0x552234u32) & 0xfdffffffu32);
                            m.w_u32(__a, __v);
                        }
                    } else {
                        if (((scene as i32) == 41i32) && ((m.r_u8(0x552504u32) as i32) < 3i32)) {
                            m.w_u8(0x552504u32, 3u8);
                            {
                                let __a = 0x552234u32;
                                let __v = (m.r_u32(0x552234u32) & 0xfdffffffu32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                    let _ = {
                        let __t7: u32 = 0x4e69e0u32;
                        let __t8: u32 = 12u32;
                        let __t9: u32 = 51u32;
                        let __t10: u32 = 2u32;
                        let __t11: u32 = 0u32;
                        (m.call(
                            0x16f040,
                            &[
                                rt::sx(__t7),
                                rt::sx(__t8),
                                rt::sx(__t9),
                                rt::sx(__t10),
                                rt::sx(__t11),
                            ],
                            &[],
                        )
                        .0 as u32)
                    };
                    m.w_u8(0x55f8e7u32, 0u8);
                    m.w_i16(0x55f8f4u32, 1i16);
                    {
                        let __t12: u8 = 13u8;
                        {
                            let _ = m.call(0x201480, &[__t12 as u64], &[]);
                        }
                    };
                }
                _ => {}
            }
        }
    } else {
        's0: {
            match (m.r_i16(0x4be2e0u32) as i32) {
                0i32 => {
                    ret = {
                        let __t13: u32 = 0x55f830u32;
                        let __t14: i32 = 0i32;
                        (m.call(0x36e540, &[rt::sx(__t13), __t14 as i64 as u64], &[])
                            .0 as i8)
                    };
                    if (ret != 0) {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __t15: u8 = 1u8;
                            {
                                let _ = m.call(0x229d50, &[__t15 as u64], &[]);
                            }
                        };
                    }
                }
                2i32 => {
                    {
                        let __t16: u32 = 0x4fe920u32;
                        {
                            let _ = m.call(0x1fca30, &[rt::sx(__t16)], &[]);
                        }
                    };
                    if ({
                        let __t17: u32 = 0x4e7ce0u32;
                        let __t18: i32 = 1i32;
                        (m.call(0x1d3340, &[rt::sx(__t17), __t18 as i64 as u64], &[])
                            .0 as i32)
                    } == {
                        let __t19: u32 = 0x4e7ce0u32;
                        let __t20: i32 = 1i32;
                        (m.call(0x1d3490, &[rt::sx(__t19), __t20 as i64 as u64], &[])
                            .0 as i32)
                    }) {
                        m.w_u8(0x4c8a58u32, 0u8);
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __t21: u8 = 1u8;
                            {
                                let _ = m.call(0x229d50, &[__t21 as u64], &[]);
                            }
                        };
                    }
                }
                _ => {}
            }
        }
    }
}

pub(super) fn run_386df0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area107_prog_386df0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
