//! Draft translations of `om42` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `om42_init` at `0x2f3720` (188 bytes), from `om42/2f3720_om42_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om42_init_2f3720(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    om42_init_2f3720_body(&mut m, pOm)
}

fn om42_init_2f3720_body(m: &mut Mem<'_>, mut pOm: u32) {
    let fp = m.enter(0x20);
    let mut pOf: u32 = 0u32;
    {
        let __a = pOm.wrapping_add(0x14 /* classOBJ_MODEL::mRno0 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x15 /* classOBJ_MODEL::mRno1 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x16 /* classOBJ_MODEL::mRno2 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x17 /* classOBJ_MODEL::mRno3 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x270 /* classOM::mTimer0 */);
        let __v = 0i16;
        m.w_i16(__a, __v);
    }
    for __i in 0..16u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_f32(
        ((fp + 0) + 0),
        Ps2F32::from_bits(0x42c80000), /* 100.0 */
    );
    m.w_f32(
        ((fp + 0) + 4),
        Ps2F32::from_bits(0x42480000), /* 50.0 */
    );
    m.w_f32(
        ((fp + 0) + 8),
        Ps2F32::from_bits(0x42480000), /* 50.0 */
    );
    m.w_f32(
        ((fp + 0) + 0xc),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    for __i in 0..16u32 {
        m.w_u8((fp + 0x10) + __i, 0);
    }
    m.w_f32(
        ((fp + 0x10) + 0),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 4),
        Ps2F32::from_bits(0x42480000), /* 50.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 8),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    m.w_f32(
        ((fp + 0x10) + 0xc),
        Ps2F32::from_bits(0x00000000), /* 0.0 */
    );
    pOf = pOm.wrapping_add(0x780);
    {
        let __a = pOf /* OM42_FREE::pHit */;
        let __v = {
            let __t1: u32 = 0x4e8080u32;
            let __t2: u8 = 5u8;
            let __t3: u8 = 1u8;
            let __t4: u32 = pOm;
            let __t5: u32 = (fp + 0);
            let __t6: u32 = (fp + 0x10);
            let __t7: i16 = 0i16;
            let __t8: i16 = 0i16;
            let __t9: i16 = 0i16;
            let __t10: u16 = 0u16;
            (super::lcall(
                m,
                fp,
                0x20,
                0x1d7e40,
                &[
                    rt::sx(__t1),
                    __t2 as u64,
                    __t3 as u64,
                    rt::sx(__t4),
                    rt::sx(__t5),
                    rt::sx(__t6),
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                    __t9 as i64 as u64,
                    __t10 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if !(m.r_u32(pOf /* OM42_FREE::pHit */) != 0) {
        {
            let __t11: u32 = 0x4a0b00u32;
            {
                let _ = super::lcall(m, fp, 0x20, 0x126f60, &[rt::sx(__t11)], &[]);
            }
        };
    }
    {
        let __a = pOm.wrapping_add(0x304 /* classOM::mWeight */);
        let __v = 0i16;
        m.w_i16(__a, __v);
    }
    m.w_i16(pOf.wrapping_add(4 /* OM42_FREE::mode */), 0i16);
    m.w_i16(pOf.wrapping_add(6 /* OM42_FREE::count */), 2i16);
    m.leave(fp);
}

pub(super) fn run_2f3720(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om42_init_2f3720_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}
