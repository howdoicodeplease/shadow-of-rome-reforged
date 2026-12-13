//! Draft translations of `area0b7` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Torch_SE_Controler_0b7_Small` at `0x351120` (520 bytes), from `area0b7/351120_Torch_SE_Controler_0b7_Small.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn torch_se_controler_0b7_small_351120(g: &mut dyn Guest, rno: i32) {
    let mut m = Mem::new(g);
    torch_se_controler_0b7_small_351120_body(&mut m, rno)
}

fn torch_se_controler_0b7_small_351120_body(m: &mut Mem<'_>, mut rno: i32) {
    let fp = m.enter(0x30);
    let mut i: u8 = 0u8;
    let mut pPl: u32 = 0u32;
    let mut distance: Ps2F32 = Ps2F32::ZERO;
    for __i in 0..32u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0) + 0),
        Ps2F32::from_bits(0x45040000), /* 2112.0 */
    );
    m.w_f32(
        (((fp + 0) + 0) + 4),
        Ps2F32::from_bits(0x43130000), /* 147.0 */
    );
    m.w_f32(
        (((fp + 0) + 0) + 8),
        Ps2F32::from_bits(0x44210000), /* 644.0 */
    );
    m.w_f32(
        (((fp + 0) + 0) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0x10) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0x10) + 0),
        Ps2F32::from_bits(0x45040000), /* 2112.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x10) + 4),
        Ps2F32::from_bits(0x43130000), /* 147.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x10) + 8),
        Ps2F32::from_bits(0x4484e000), /* 1063.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x10) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    pPl = {
        let __t1: u32 = 0x4e69e0u32;
        let __t2: i32 = 0i32;
        let __t3: u32 = 0x0u32;
        (super::lcall(
            m,
            fp,
            0x30,
            0x16e300,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    if (rno == 0i32) {
        i = 0u8;
        'l0: loop {
            m.step();
            if !((i as i32) < 2i32) {
                break;
            }
            m.w_i8(0x4b1e80u32.wrapping_add((i as u32)), (-1i8));
            i = ((i as i32).wrapping_add(1i32) as u8);
        }
        {
            let __t4: u8 = 1u8;
            {
                let _ = super::lcall(m, fp, 0x30, 0x229d50, &[__t4 as u64], &[]);
            }
        };
    }
    i = 0u8;
    'l0: loop {
        m.step();
        if !((i as i32) < 2i32) {
            break;
        }
        {
            let __t5: u32 = (fp + 0x20);
            let __t6: u32 =
                m.r_u32(0x504cc0u32.wrapping_add(0x3160 /* classSNDSYS::mpListen_pos */));
            torch_se_controler_0b7_small_351120__vu0copyvector(m, __t5, __t6)
        };
        m.w_f32(
            (fp + 0x20).wrapping_add(0xc),
            Ps2F32::from_bits(0x3f800000), /* 1.0 */
        );
        distance = {
            let __t7: u32 = (fp + 0x20);
            let __t8: u32 = (fp + 0).wrapping_add((i as u32).wrapping_mul(0x10));
            super::lcall(m, fp, 0x30, 0x132b00, &[rt::sx(__t7), rt::sx(__t8)], &[]).1
        };
        if distance.ps2_lt(Ps2F32::from_bits(0x442f0000) /* 700.0 */) {
            if ((m.r_i8(0x4b1e80u32.wrapping_add((i as u32))) as i32) != (-1i32)) {
                {
                    let __t9: u32 = (((m.r_i8(0x4b1e80u32.wrapping_add((i as u32))) as i32)
                        .wrapping_shl(24u32)
                        | 0x30c00i32) as u32);
                    let __t10: u32 = (0xb79i32.wrapping_add((i as i32)) as u32);
                    let __t11: u32 = (fp + 0).wrapping_add((i as u32).wrapping_mul(0x10));
                    let __t12: u32 = 4u32;
                    let __t13: i8 = 0i8;
                    let __t14: u8 = 0u8;
                    {
                        let _ = super::lcall(
                            m,
                            fp,
                            0x30,
                            0x22ba60,
                            &[
                                rt::sx(__t9),
                                rt::sx(__t10),
                                rt::sx(__t11),
                                rt::sx(__t12),
                                __t13 as i64 as u64,
                                __t14 as u64,
                            ],
                            &[],
                        );
                    }
                };
            } else {
                {
                    let __t15: u32 =
                        (((m.r_u8(0x4b15c0u32) as i32).wrapping_shl(24u32) | 0x30c00i32) as u32);
                    let __t16: u32 = (0xb79i32.wrapping_add((i as i32)) as u32);
                    let __t17: u32 = (fp + 0).wrapping_add((i as u32).wrapping_mul(0x10));
                    let __t18: u32 = 0u32;
                    let __t19: i8 = 0i8;
                    let __t20: u8 = 0u8;
                    {
                        let _ = super::lcall(
                            m,
                            fp,
                            0x30,
                            0x22ba60,
                            &[
                                rt::sx(__t15),
                                rt::sx(__t16),
                                rt::sx(__t17),
                                rt::sx(__t18),
                                __t19 as i64 as u64,
                                __t20 as u64,
                            ],
                            &[],
                        );
                    }
                };
                {
                    let __a = 0x4b1e80u32.wrapping_add((i as u32));
                    let __v = (m.r_u8(0x4b15c0u32) as i8);
                    m.w_i8(__a, __v);
                }
                if (({
                    {
                        let __a = 0x4b15c0u32;
                        let __v = ((m.r_u8(0x4b15c0u32) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                    let __t21: u8 = m.r_u8(0x4b15c0u32);
                    __t21
                } as i32)
                    >= 24i32)
                {
                    m.w_u8(0x4b15c0u32, 16u8);
                }
            }
        } else {
            {
                let __t22: u32 = (((m.r_i8(0x4b1e80u32.wrapping_add((i as u32))) as i32)
                    .wrapping_shl(24u32)
                    | 0x30c00i32) as u32);
                let __t23: u32 = (0xb79i32.wrapping_add((i as i32)) as u32);
                {
                    let _ =
                        super::lcall(m, fp, 0x30, 0x22acf0, &[rt::sx(__t22), rt::sx(__t23)], &[]);
                }
            };
            m.w_i8(0x4b1e80u32.wrapping_add((i as u32)), (-1i8));
        }
        i = ((i as i32).wrapping_add(1i32) as u8);
    }
    m.leave(fp);
}

fn torch_se_controler_0b7_small_351120__vu0copyvector(m: &mut Mem<'_>, mut v0: u32, mut v1: u32) {
    let mut t: i128 = 0i128;
    {
        let mut r__t1: u128 = 0u128;
        let mut r__t2: u128 = rt::sx((v0) as u32) as u128;
        let mut r__t3: u128 = rt::sx((v1) as u32) as u128;
        // lq %0,0(%2)
        r__t1 = m.r_u128((r__t3 as u32));
        // sq %0,0(%1)
        m.w_u128((r__t2 as u32), r__t1);
        t = (r__t1 as i128);
        v0 = (r__t2 as u32);
    }
}

pub(super) fn run_351120(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        torch_se_controler_0b7_small_351120_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `Torch_SE_Controler_0b7` at `0x351330` (536 bytes), from `area0b7/351330_Torch_SE_Controler_0b7.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn torch_se_controler_0b7_351330(g: &mut dyn Guest, rno: i32) {
    let mut m = Mem::new(g);
    torch_se_controler_0b7_351330_body(&mut m, rno)
}

fn torch_se_controler_0b7_351330_body(m: &mut Mem<'_>, mut rno: i32) {
    let fp = m.enter(0x80);
    let mut i: u8 = 0u8;
    let mut pPl: u32 = 0u32;
    let mut distance: Ps2F32 = Ps2F32::ZERO;
    for __i in 0..112u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0) + 0),
        Ps2F32::from_bits(0x45150000), /* 2384.0 */
    );
    m.w_f32(
        (((fp + 0) + 0) + 4),
        Ps2F32::from_bits(0x43270000), /* 167.0 */
    );
    m.w_f32(
        (((fp + 0) + 0) + 8),
        Ps2F32::from_bits(0xc1e80000), /* -29.0 */
    );
    m.w_f32(
        (((fp + 0) + 0) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0x10) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0x10) + 0),
        Ps2F32::from_bits(0x45150000), /* 2384.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x10) + 4),
        Ps2F32::from_bits(0x43270000), /* 167.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x10) + 8),
        Ps2F32::from_bits(0x432f0000), /* 175.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x10) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0x20) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0x20) + 0),
        Ps2F32::from_bits(0x44e14000), /* 1802.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x20) + 4),
        Ps2F32::from_bits(0x43270000), /* 167.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x20) + 8),
        Ps2F32::from_bits(0x43f28000), /* 485.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x20) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0x30) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0x30) + 0),
        Ps2F32::from_bits(0x45415000), /* 3093.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x30) + 4),
        Ps2F32::from_bits(0x43120000), /* 146.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x30) + 8),
        Ps2F32::from_bits(0xc4268000), /* -666.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x30) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0x40) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0x40) + 0),
        Ps2F32::from_bits(0x45415000), /* 3093.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x40) + 4),
        Ps2F32::from_bits(0x43110000), /* 145.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x40) + 8),
        Ps2F32::from_bits(0xc3de0000), /* -444.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x40) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0x50) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0x50) + 0),
        Ps2F32::from_bits(0x45279000), /* 2681.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x50) + 4),
        Ps2F32::from_bits(0x43120000), /* 146.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x50) + 8),
        Ps2F32::from_bits(0x43d80000), /* 432.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x50) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    for __i in 0..16u32 {
        m.w_u8(((fp + 0) + 0x60) + __i, 0);
    }
    m.w_f32(
        (((fp + 0) + 0x60) + 0),
        Ps2F32::from_bits(0x451ae000), /* 2478.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x60) + 4),
        Ps2F32::from_bits(0x43110000), /* 145.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x60) + 8),
        Ps2F32::from_bits(0x43d80000), /* 432.0 */
    );
    m.w_f32(
        (((fp + 0) + 0x60) + 0xc),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    pPl = {
        let __t1: u32 = 0x4e69e0u32;
        let __t2: i32 = 0i32;
        let __t3: u32 = 0x0u32;
        (super::lcall(
            m,
            fp,
            0x80,
            0x16e300,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    if (rno == 0i32) {
        i = 0u8;
        'l0: loop {
            m.step();
            if !((i as i32) < 7i32) {
                break;
            }
            m.w_i8(0x4b1e78u32.wrapping_add((i as u32)), (-1i8));
            i = ((i as i32).wrapping_add(1i32) as u8);
        }
        {
            let __t4: u8 = 1u8;
            {
                let _ = super::lcall(m, fp, 0x80, 0x229d50, &[__t4 as u64], &[]);
            }
        };
    }
    i = 0u8;
    'l0: loop {
        m.step();
        if !((i as i32) < 7i32) {
            break;
        }
        {
            let __t5: u32 = (fp + 0x70);
            let __t6: u32 =
                m.r_u32(0x504cc0u32.wrapping_add(0x3160 /* classSNDSYS::mpListen_pos */));
            torch_se_controler_0b7_351330__vu0copyvector(m, __t5, __t6)
        };
        m.w_f32(
            (fp + 0x70).wrapping_add(0xc),
            Ps2F32::from_bits(0x3f800000), /* 1.0 */
        );
        distance = {
            let __t7: u32 = (fp + 0x70);
            let __t8: u32 = (fp + 0).wrapping_add((i as u32).wrapping_mul(0x10));
            super::lcall(m, fp, 0x80, 0x132b00, &[rt::sx(__t7), rt::sx(__t8)], &[]).1
        };
        if distance.ps2_lt(Ps2F32::from_bits(0x442f0000) /* 700.0 */) {
            if ((m.r_i8(0x4b1e78u32.wrapping_add((i as u32))) as i32) != (-1i32)) {
                {
                    let __t9: u32 = (((m.r_i8(0x4b1e78u32.wrapping_add((i as u32))) as i32)
                        .wrapping_shl(24u32)
                        | 0x20c00i32) as u32);
                    let __t10: u32 = (0xb71i32.wrapping_add((i as i32)) as u32);
                    let __t11: u32 = (fp + 0).wrapping_add((i as u32).wrapping_mul(0x10));
                    let __t12: u32 = 4u32;
                    let __t13: i8 = 0i8;
                    let __t14: u8 = 0u8;
                    {
                        let _ = super::lcall(
                            m,
                            fp,
                            0x80,
                            0x22ba60,
                            &[
                                rt::sx(__t9),
                                rt::sx(__t10),
                                rt::sx(__t11),
                                rt::sx(__t12),
                                __t13 as i64 as u64,
                                __t14 as u64,
                            ],
                            &[],
                        );
                    }
                };
            } else {
                {
                    let __t15: u32 =
                        (((m.r_u8(0x4b1e70u32) as i32).wrapping_shl(24u32) | 0x20c00i32) as u32);
                    let __t16: u32 = (0xb71i32.wrapping_add((i as i32)) as u32);
                    let __t17: u32 = (fp + 0).wrapping_add((i as u32).wrapping_mul(0x10));
                    let __t18: u32 = 0u32;
                    let __t19: i8 = 0i8;
                    let __t20: u8 = 0u8;
                    {
                        let _ = super::lcall(
                            m,
                            fp,
                            0x80,
                            0x22ba60,
                            &[
                                rt::sx(__t15),
                                rt::sx(__t16),
                                rt::sx(__t17),
                                rt::sx(__t18),
                                __t19 as i64 as u64,
                                __t20 as u64,
                            ],
                            &[],
                        );
                    }
                };
                {
                    let __a = 0x4b1e78u32.wrapping_add((i as u32));
                    let __v = (m.r_u8(0x4b1e70u32) as i8);
                    m.w_i8(__a, __v);
                }
                if (({
                    {
                        let __a = 0x4b1e70u32;
                        let __v = ((m.r_u8(0x4b1e70u32) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                    let __t21: u8 = m.r_u8(0x4b1e70u32);
                    __t21
                } as i32)
                    >= 8i32)
                {
                    m.w_u8(0x4b1e70u32, 0u8);
                }
            }
        } else {
            {
                let __t22: u32 = (((m.r_i8(0x4b1e78u32.wrapping_add((i as u32))) as i32)
                    .wrapping_shl(24u32)
                    | 0x20c00i32) as u32);
                let __t23: u32 = (0xb71i32.wrapping_add((i as i32)) as u32);
                {
                    let _ =
                        super::lcall(m, fp, 0x80, 0x22acf0, &[rt::sx(__t22), rt::sx(__t23)], &[]);
                }
            };
            m.w_i8(0x4b1e78u32.wrapping_add((i as u32)), (-1i8));
        }
        i = ((i as i32).wrapping_add(1i32) as u8);
    }
    m.leave(fp);
}

fn torch_se_controler_0b7_351330__vu0copyvector(m: &mut Mem<'_>, mut v0: u32, mut v1: u32) {
    let mut t: i128 = 0i128;
    {
        let mut r__t1: u128 = 0u128;
        let mut r__t2: u128 = rt::sx((v0) as u32) as u128;
        let mut r__t3: u128 = rt::sx((v1) as u32) as u128;
        // lq %0,0(%2)
        r__t1 = m.r_u128((r__t3 as u32));
        // sq %0,0(%1)
        m.w_u128((r__t2 as u32), r__t1);
        t = (r__t1 as i128);
        v0 = (r__t2 as u32);
    }
}

pub(super) fn run_351330(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        torch_se_controler_0b7_351330_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `area0b7_main` at `0x351550` (976 bytes), from `area0b7/351550_area0b7_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0b7_main_351550(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0b7_main_351550_body(&mut m, pArea, rno)
}

fn area0b7_main_351550_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let mut pEfc: u32 = 0u32;
    let mut i: i32 = 0i32;
    pEfc = m.r_u32(pArea.wrapping_add(0x10 /* classAREA::mpEfc */));
    's0: {
        match ({
            let __t1: u32 = 0x551c00u32;
            let __t2: u16 = m.r_u16(0x4be2e8u32);
            (m.call(0x2f2490, &[rt::sx(__t1), __t2 as u64], &[]).0 as u16)
        } as i32)
        {
            0i32 | 2i32 => {
                {
                    let __t3: i32 = rno;
                    {
                        let _ = m.call(0x351330, &[__t3 as i64 as u64], &[]);
                    }
                };
                {
                    let __t4: i32 = rno;
                    {
                        let _ = m.call(0x351120, &[__t4 as i64 as u64], &[]);
                    }
                };
            }
            1i32 => {
                if ({
                    let __t5: u32 = 0x4e8080u32;
                    let __t6: u8 = 1u8;
                    let __t7: u8 = 5u8;
                    let __t8: u8 = 2u8;
                    let __t9: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t5),
                            __t6 as u64,
                            __t7 as u64,
                            __t8 as u64,
                            __t9 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t10: u8 = 1u8;
                        {
                            let _ = m.call(0x229d50, &[__t10 as u64], &[]);
                        }
                    };
                }
                {
                    let __t11: i32 = rno;
                    {
                        let _ = m.call(0x351330, &[__t11 as i64 as u64], &[]);
                    }
                };
                {
                    let __t12: i32 = rno;
                    {
                        let _ = m.call(0x351120, &[__t12 as i64 as u64], &[]);
                    }
                };
            }
            3i32 => {
                if ((m.r_u32(0x552240u32) & 0x8000u32) != 0) {
                    m.w_u8(pArea /* classAREA::m0 */, 255u8);
                }
                if ((m.r_u8(pArea /* classAREA::m0 */) as i32) == 0i32) {
                    if ((m.r_u8(pArea.wrapping_add(1 /* classAREA::m1 */)) as i32) == 0i32) {
                        {
                            let __t13 = pArea.wrapping_add(1 /* classAREA::m1 */);
                            {
                                let __a = __t13;
                                let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i16(pArea.wrapping_add(0xa /* classAREA::ma */), 1i16);
                    } else {
                        if (({
                            let __t14 = pArea.wrapping_add(0xa /* classAREA::ma */);
                            {
                                let __a = __t14;
                                let __v = ((m.r_i16(__t14) as i32).wrapping_sub(1i32) as i16);
                                m.w_i16(__a, __v);
                            }
                            let __t15: i16 = m.r_i16(__t14);
                            __t15
                        } as i32)
                            == 0i32)
                        {
                            {
                                let __t16 = pArea /* classAREA::m0 */;
                                {
                                    let __a = __t16;
                                    let __v = ((m.r_u8(__t16) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_u8(pArea.wrapping_add(1 /* classAREA::m1 */), 0u8);
                            let _ = {
                                let __t17: u32 = 0x4f0830u32;
                                let __t18: i16 = 10i16;
                                let __t19: u8 = 255u8;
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
                                let __a = 0x552240u32;
                                let __v = (m.r_u32(0x552240u32) | 0x8000u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                }
                {
                    let __t21 = pArea.wrapping_add(0x17 /* classAREA::m17 */);
                    {
                        let __a = __t21;
                        let __v = ((m.r_u8(__t21) as i32).wrapping_add(128i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !(i < 4i32) {
                        break;
                    }
                    if ((m.r_u32(
                        (0x551c00u32.wrapping_add(0x948 /* classSAVEDATA::mFlag */))
                            .wrapping_add(((i as u32).wrapping_shr(5u32)).wrapping_mul(4)),
                    ) & (1i32.wrapping_shl(((i & 31i32) as u32)) as u32))
                        != 0)
                    {
                        {
                            let __t22 = pArea.wrapping_add(0x17 /* classAREA::m17 */);
                            {
                                let __a = __t22;
                                let __v = ((m.r_u8(__t22) as i32).wrapping_add(24i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                    i = i.wrapping_add(1i32);
                }
                if ({
                    let __t23: u32 = 0x4e8080u32;
                    let __t24: u8 = 1u8;
                    let __t25: u8 = 5u8;
                    let __t26: u8 = 0u8;
                    let __t27: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t23),
                            __t24 as u64,
                            __t25 as u64,
                            __t26 as u64,
                            __t27 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    m.w_u8(0x4be2f5u32, 3u8);
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t28: u32 = 0x547280u32;
                        let __t29: u32 = pEfc;
                        {
                            let _ = m.call(0x2e60e0, &[rt::sx(__t28), rt::sx(__t29)], &[]);
                        }
                    };
                }
                if ((({
                    let __t30: u32 = 0x551c00u32;
                    let __t31: u8 = area0b7_main_351550__pl_item_lv(m);
                    let __t32: u32 = 138u32;
                    (m.call(0x219f30, &[rt::sx(__t30), __t31 as u64, rt::sx(__t32)], &[])
                        .0 as u8)
                } as i32)
                    == 1i32)
                    && ((m.r_u8(0x552505u32) as i32) == 64i32))
                {
                    {
                        let __a = 0x552234u32;
                        let __v = (m.r_u32(0x552234u32) | 0x400000u32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t33: i32 = rno;
                    {
                        let _ = m.call(0x351330, &[__t33 as i64 as u64], &[]);
                    }
                };
                {
                    let __t34: i32 = rno;
                    {
                        let _ = m.call(0x351120, &[__t34 as i64 as u64], &[]);
                    }
                };
            }
            4i32 => {
                if ({
                    let __t35: u32 = 0x4e8080u32;
                    let __t36: u8 = 1u8;
                    let __t37: u8 = 5u8;
                    let __t38: u8 = 2u8;
                    let __t39: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t35),
                            __t36 as u64,
                            __t37 as u64,
                            __t38 as u64,
                            __t39 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    m.w_u8(0x4be2f5u32, 4u8);
                    m.w_u16(0x4be2e4u32, 3u16);
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                }
                if (m.r_u8(0x552512u32) != 0) {
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t40: i32 = rno;
                    {
                        let _ = m.call(0x351330, &[__t40 as i64 as u64], &[]);
                    }
                };
                {
                    let __t41: i32 = rno;
                    {
                        let _ = m.call(0x351120, &[__t41 as i64 as u64], &[]);
                    }
                };
            }
            _ => {}
        }
    }
    if (pEfc != 0) {
        if ((m.r_u8(pArea.wrapping_add(0x17 /* classAREA::m17 */)) as i32)
            > (m.r_u8(pArea.wrapping_add(0x14 /* classAREA::m14 */)) as i32))
        {
            {
                let __t42 = pArea.wrapping_add(0x14 /* classAREA::m14 */);
                {
                    let __a = __t42;
                    let __v = ((m.r_u8(__t42) as i32).wrapping_add(4i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            {
                let __t43 = pArea.wrapping_add(0x15 /* classAREA::m15 */);
                {
                    let __a = __t43;
                    let __v = ((m.r_u8(__t43) as i32).wrapping_add(4i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            {
                let __t44 = pArea.wrapping_add(0x16 /* classAREA::m16 */);
                {
                    let __a = __t44;
                    let __v = ((m.r_u8(__t44) as i32).wrapping_add(4i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
        }
        {
            let __a = pEfc.wrapping_add(0x1c /* SCREFC_HDR::mRgba */);
            let __v = (((m.r_u8(pArea.wrapping_add(0x16 /* classAREA::m16 */)) as i32)
                .wrapping_shl(16u32))
            .wrapping_add(
                (m.r_u8(pArea.wrapping_add(0x14 /* classAREA::m14 */)) as i32).wrapping_add(
                    (m.r_u8(pArea.wrapping_add(0x15 /* classAREA::m15 */)) as i32)
                        .wrapping_shl(8u32),
                ),
            ) as u32)
                .wrapping_add(0x80000000u32);
            m.w_u32(__a, __v);
        }
    }
}

fn area0b7_main_351550__pl_item_lv(m: &mut Mem<'_>) -> u8 {
    return ((if area0b7_main_351550__pl_kind_is_main(m) {
        0i32
    } else {
        (if (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
            1i32
        } else {
            2i32
        })
    }) as u8);
}

fn area0b7_main_351550__pl_kind_is_main(m: &mut Mem<'_>) -> bool {
    return ((((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 0i32)
        || (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

pub(super) fn run_351550(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0b7_main_351550_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `area0b7_init` at `0x351920` (1424 bytes), from `area0b7/351920_area0b7_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0b7_init_351920(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0b7_init_351920_body(&mut m, pArea, rno)
}

fn area0b7_init_351920_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let mut pAtr: u32 = 0u32;
    let mut j: i32 = 0i32;
    let mut i: i32 = 0i32;
    let mut pPl: u32 = 0u32;
    's0: {
        match ({
            let __t1: u32 = 0x551c00u32;
            let __t2: u16 = m.r_u16(0x4be2e8u32);
            (m.call(0x2f2490, &[rt::sx(__t1), __t2 as u64], &[]).0 as u16)
        } as i32)
        {
            0i32 | 1i32 => {
                {
                    let __t3: u32 = 0x260c00u32;
                    let __t4: u32 = 0xb70u32;
                    let __t5: u32 = 0x0u32;
                    let __t6: u32 = 0u32;
                    let __t7: i8 = 0i8;
                    let __t8: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t3),
                                rt::sx(__t4),
                                rt::sx(__t5),
                                rt::sx(__t6),
                                __t7 as i64 as u64,
                                __t8 as u64,
                            ],
                            &[],
                        );
                    }
                };
                if ({
                    pAtr = {
                        let __t9: u32 = 0x4e8080u32;
                        let __t10: u8 = 9u8;
                        let __t11: u8 = 0u8;
                        let __t12: u8 = 1u8;
                        (m.call(
                            0x1d7b90,
                            &[rt::sx(__t9), __t10 as u64, __t11 as u64, __t12 as u64],
                            &[],
                        )
                        .0 as u32)
                    };
                    let __t13: u32 = pAtr;
                    __t13
                } != 0)
                {
                    {
                        let __t14 = pAtr.wrapping_add(off!(ACT_ATR_PARAM, Flags));
                        {
                            let __a = __t14;
                            let __v = (((m.r_u16(__t14) as i32) | 2i32) as u16);
                            m.w_u16(__a, __v);
                        }
                    }
                }
                {
                    let __t15: i32 = rno;
                    {
                        let _ = m.call(0x351330, &[__t15 as i64 as u64], &[]);
                    }
                };
                {
                    let __t16: i32 = rno;
                    {
                        let _ = m.call(0x351120, &[__t16 as i64 as u64], &[]);
                    }
                };
            }
            3i32 => {
                {
                    let __a = pArea.wrapping_add(0x10 /* classAREA::mpEfc */);
                    let __v = {
                        let __t17: u32 = 0x547280u32;
                        let __t18: i32 = 21i32;
                        let __t19: i32 = 1i32;
                        (m.call(
                            0x2e6170,
                            &[rt::sx(__t17), __t18 as i64 as u64, __t19 as i64 as u64],
                            &[],
                        )
                        .0 as u32)
                    };
                    m.w_u32(__a, __v);
                }
                m.w_u8(pArea.wrapping_add(0x14 /* classAREA::mCol */), 128u8);
                m.w_u8(
                    (pArea.wrapping_add(0x14 /* classAREA::mCol */)).wrapping_add(1),
                    128u8,
                );
                m.w_u8(
                    (pArea.wrapping_add(0x14 /* classAREA::mCol */)).wrapping_add(2),
                    128u8,
                );
                m.w_u8(
                    (pArea.wrapping_add(0x14 /* classAREA::mCol */)).wrapping_add(3),
                    128u8,
                );
                {
                    let __a = 0x552548u32;
                    let __v = (m.r_u32(0x552548u32) & 0xfffffffeu32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x552548u32;
                    let __v = (m.r_u32(0x552548u32) & 0xfffffffdu32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x552548u32;
                    let __v = (m.r_u32(0x552548u32) & 0xfffffffbu32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x552548u32;
                    let __v = (m.r_u32(0x552548u32) & 0xfffffff7u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __t20: u8 = 64u8;
                    let __t21: u8 = 2u8;
                    area0b7_init_351920__stage_set_b(m, __t20, __t21)
                };
            }
            2i32 => {
                {
                    let __t22: u32 = 0x503b80u32;
                    let __t23: u32 = 8u32;
                    let __t24: bool = false;
                    {
                        let _ =
                            m.call(0x226660, &[rt::sx(__t22), rt::sx(__t23), __t24 as u64], &[]);
                    }
                };
                {
                    let __t25: u32 = 0x503b80u32;
                    let __t26: u32 = 9u32;
                    let __t27: bool = false;
                    {
                        let _ =
                            m.call(0x226660, &[rt::sx(__t25), rt::sx(__t26), __t27 as u64], &[]);
                    }
                };
                {
                    let __t28: u32 = 0x503b80u32;
                    let __t29: u32 = 10u32;
                    let __t30: bool = false;
                    {
                        let _ =
                            m.call(0x226660, &[rt::sx(__t28), rt::sx(__t29), __t30 as u64], &[]);
                    }
                };
                {
                    let __t31: u32 = 0x503b80u32;
                    let __t32: u32 = 11u32;
                    let __t33: bool = false;
                    {
                        let _ =
                            m.call(0x226660, &[rt::sx(__t31), rt::sx(__t32), __t33 as u64], &[]);
                    }
                };
                {
                    let __t34: u32 = 0x260c00u32;
                    let __t35: u32 = 0xb70u32;
                    let __t36: u32 = 0x0u32;
                    let __t37: u32 = 0u32;
                    let __t38: i8 = 0i8;
                    let __t39: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t34),
                                rt::sx(__t35),
                                rt::sx(__t36),
                                rt::sx(__t37),
                                __t38 as i64 as u64,
                                __t39 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
            4i32 => {
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !(i < 4i32) {
                        break;
                    }
                    pPl = 0x4be200u32.wrapping_add((i.wrapping_mul(136i32) as u32));
                    j = 0i32;
                    'l2: loop {
                        m.step();
                        if !(j < 13i32) {
                            break;
                        }
                        if (j != 10i32) {
                            m.w_i16(
                                (pPl.wrapping_add(0x154 /* PL_DATA::slot */))
                                    .wrapping_add((j as u32).wrapping_mul(8)), /* EQUIP_SLOT::no */
                                (-1i16),
                            );
                            m.w_i16(
                                ((pPl.wrapping_add(0x154 /* PL_DATA::slot */))
                                    .wrapping_add((j as u32).wrapping_mul(8)))
                                .wrapping_add(2 /* EQUIP_SLOT::num */),
                                0i16,
                            );
                            m.w_u16(
                                ((pPl.wrapping_add(0x154 /* PL_DATA::slot */))
                                    .wrapping_add((j as u32).wrapping_mul(8)))
                                .wrapping_add(6 /* EQUIP_SLOT::flag */),
                                0xffffu16,
                            );
                        }
                        j = j.wrapping_add(1i32);
                    }
                    if (({
                        let __t40: u16 = m.r_u16(pPl.wrapping_add(0x138 /* PL_DATA::kind */));
                        area0b7_init_351920__item_lv(m, __t40)
                    } as i32)
                        == 1i32)
                    {
                        {
                            let __a = (pPl.wrapping_add(0x154 /* PL_DATA::slot */)).wrapping_add(0x60) /* EQUIP_SLOT::no */;
                            let __v = m.r_i16(0x4be55au32);
                            m.w_i16(__a, __v);
                        }
                        m.w_i16(
                            ((pPl.wrapping_add(0x154 /* PL_DATA::slot */)).wrapping_add(0x60))
                                .wrapping_add(2 /* EQUIP_SLOT::num */),
                            0i16,
                        );
                        m.w_u16(
                            ((pPl.wrapping_add(0x154 /* PL_DATA::slot */)).wrapping_add(0x60))
                                .wrapping_add(6 /* EQUIP_SLOT::flag */),
                            0xffffu16,
                        );
                    }
                    i = i.wrapping_add(1i32);
                }
                m.w_u8(0x4be2fcu32, 2u8);
                if ({
                    let __t41: u32 = 0x551c00u32;
                    let __t42: u8 = area0b7_init_351920__pl_item_lv(m);
                    let __t43: u32 = 138u32;
                    (m.call(0x219f30, &[rt::sx(__t41), __t42 as u64, rt::sx(__t43)], &[])
                        .0 as u8)
                } != 0)
                {
                    if ({
                        pAtr = {
                            let __t44: u32 = 0x4e8080u32;
                            let __t45: u8 = 9u8;
                            let __t46: u8 = 0u8;
                            let __t47: u8 = 1u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t44), __t45 as u64, __t46 as u64, __t47 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t48: u32 = pAtr;
                        __t48
                    } != 0)
                    {
                        {
                            let __t49 = pAtr.wrapping_add(off!(ACT_ATR_PARAM, Flags));
                            {
                                let __a = __t49;
                                let __v = (((m.r_u16(__t49) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if ({
                        pAtr = {
                            let __t50: u32 = 0x4e8080u32;
                            let __t51: u8 = 5u8;
                            let __t52: u8 = 2u8;
                            let __t53: u8 = 0u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t50), __t51 as u64, __t52 as u64, __t53 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t54: u32 = pAtr;
                        __t54
                    } != 0)
                    {
                        {
                            let __t55 = pAtr.wrapping_add(off!(ACT_ATR_PARAM, Flags));
                            {
                                let __a = __t55;
                                let __v = (((m.r_u16(__t55) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                } else {
                    if ({
                        pAtr = {
                            let __t56: u32 = 0x4e8080u32;
                            let __t57: u8 = 9u8;
                            let __t58: u8 = 0u8;
                            let __t59: u8 = 1u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t56), __t57 as u64, __t58 as u64, __t59 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t60: u32 = pAtr;
                        __t60
                    } != 0)
                    {
                        {
                            let __t61 = pAtr.wrapping_add(off!(ACT_ATR_PARAM, Flags));
                            {
                                let __a = __t61;
                                let __v = (((m.r_u16(__t61) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if ({
                        pAtr = {
                            let __t62: u32 = 0x4e8080u32;
                            let __t63: u8 = 5u8;
                            let __t64: u8 = 2u8;
                            let __t65: u8 = 0u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t62), __t63 as u64, __t64 as u64, __t65 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t66: u32 = pAtr;
                        __t66
                    } != 0)
                    {
                        {
                            let __t67 = pAtr.wrapping_add(off!(ACT_ATR_PARAM, Flags));
                            {
                                let __a = __t67;
                                let __v = (((m.r_u16(__t67) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                }
                {
                    let __t68: i32 = rno;
                    {
                        let _ = m.call(0x351330, &[__t68 as i64 as u64], &[]);
                    }
                };
                {
                    let __t69: i32 = rno;
                    {
                        let _ = m.call(0x351120, &[__t69 as i64 as u64], &[]);
                    }
                };
            }
            _ => {}
        }
    }
    if ({
        pAtr = {
            let __t70: u32 = 0x4e8080u32;
            let __t71: u8 = 3u8;
            let __t72: u8 = 4u8;
            let __t73: u8 = 255u8;
            (m.call(
                0x1d7b90,
                &[rt::sx(__t70), __t71 as u64, __t72 as u64, __t73 as u64],
                &[],
            )
            .0 as u32)
        };
        let __t74: u32 = pAtr;
        __t74
    } != 0)
    {
        {
            let __t75 = pAtr.wrapping_add(off!(ACT_ATR_PARAM, Flags));
            {
                let __a = __t75;
                let __v = (((m.r_u16(__t75) as i32) | 2i32) as u16);
                m.w_u16(__a, __v);
            }
        }
    }
    {
        let __t76: i32 = 0i32;
        let __t77: i32 = 3i32;
        let __t78: Ps2F32 = Ps2F32::from_bits(0x40800000) /* 4.0 */;
        let __t79: Ps2F32 = Ps2F32::from_bits(0xc3820000) /* -260.0 */;
        let __t80: Ps2F32 = Ps2F32::from_bits(0xc5055000) /* -2133.0 */;
        let __t81: i16 = 0i16;
        let __t82: Ps2F32 = Ps2F32::from_bits(0x42480000) /* 50.0 */;
        let __t83: Ps2F32 = Ps2F32::from_bits(0x44bb8000) /* 1500.0 */;
        let __t84: Ps2F32 = Ps2F32::from_bits(0x44480000) /* 800.0 */;
        let __t85: i32 = 0i32;
        {
            let _ = m.call(
                0x2ef740,
                &[
                    __t76 as i64 as u64,
                    __t77 as i64 as u64,
                    __t81 as i64 as u64,
                    __t85 as i64 as u64,
                ],
                &[__t78, __t79, __t80, __t82, __t83, __t84],
            );
        }
    };
}

fn area0b7_init_351920__pl_item_lv(m: &mut Mem<'_>) -> u8 {
    return ((if area0b7_init_351920__pl_kind_is_main(m) {
        0i32
    } else {
        (if (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
            1i32
        } else {
            2i32
        })
    }) as u8);
}

fn area0b7_init_351920__pl_kind_is_main(m: &mut Mem<'_>) -> bool {
    return ((((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 0i32)
        || (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

fn area0b7_init_351920__item_lv(m: &mut Mem<'_>, mut kind: u16) -> u8 {
    return ((if ((((kind as i32).wrapping_shr(4u32) & 15i32) == 0i32)
        || (((kind as i32).wrapping_shr(4u32) & 15i32) == 3i32))
    {
        0i32
    } else {
        (if (((kind as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
            1i32
        } else {
            2i32
        })
    }) as u8);
}

fn area0b7_init_351920__stage_set_b(m: &mut Mem<'_>, mut stage: u8, mut sub: u8) {
    if ((m.r_u8(0x552505u32) as i32) < (stage as i32)) {
        m.w_u8(0x552505u32, stage);
        m.w_u8(0x552504u32, sub);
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
        if (((m.r_u8(0x552505u32) as i32) == (stage as i32))
            && ((m.r_u8(0x552504u32) as i32) < (sub as i32)))
        {
            m.w_u8(0x552504u32, sub);
            {
                let __a = 0x552234u32;
                let __v = (m.r_u32(0x552234u32) & 0xfdffffffu32);
                m.w_u32(__a, __v);
            }
        }
    }
}

pub(super) fn run_351920(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0b7_init_351920_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::ACT_ATR_PARAM, Flags) == 0x4);
};
