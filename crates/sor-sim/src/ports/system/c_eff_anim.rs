//! Draft translations of `c_eff_anim` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classEFFANIM::load` at `0x3e5340` (608 bytes), from `c_eff_anim/3e5340_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn load_3e5340(
    g: &mut dyn Guest,
    this: u32,
    pData: u32,
    kind: u32,
    frame: u8,
    tex_no: u8,
    seq_max: u8,
) -> u32 {
    let mut m = Mem::new(g);
    load_3e5340_body(&mut m, this, pData, kind, frame, tex_no, seq_max)
}

fn load_3e5340_body(
    m: &mut Mem<'_>,
    this: u32,
    mut pData: u32,
    mut kind: u32,
    mut frame: u8,
    mut tex_no: u8,
    mut seq_max: u8,
) -> u32 {
    let mut i: u32 = 0u32;
    let mut j: u32 = 0u32;
    let mut dbp: u32 = 0u32;
    let mut dpsm: u32 = 0u32;
    let mut w: u32 = 0u32;
    let mut h: u32 = 0u32;
    let mut pClut: u32 = 0u32;
    let mut pHead: u32 = 0u32;
    let mut tex0: u64 = 0u64;
    pHead = pData;
    if (m.r_u32(pHead /* EFFANIM_DATA::mMagic */) != m.r_u32(0x4af228u32)) {
        return 0u32;
    }
    i = 0u32;
    'l0: loop {
        m.step();
        if !(i < 3u32) {
            break;
        }
        if !(m.r_i32((this /* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)) /* EFFANIM_WORK::mUse */) != 0) {
            break 'l0;
        }
        i = i.wrapping_add(1u32);
    }
    if (i >= 3u32) {
        return 0u32;
    }
    if !(seq_max != 0) {
        seq_max = 4u8;
    }
    m.w_i32(
        (this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)), /* EFFANIM_WORK::mUse */
        1i32,
    );
    {
        let __a = ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(4 /* EFFANIM_WORK::mpTex */);
        let __v = {
            let __t1: u32 = 0x4ecd50u32;
            let __t2: u32 = pData.wrapping_add(0x20);
            let __t3: u8 = frame;
            let __t4: u32 = kind;
            let __t5: u32 = 2u32;
            (m.call(
                0x12f1d0,
                &[
                    rt::sx(__t1),
                    rt::sx(__t2),
                    __t3 as u64,
                    rt::sx(__t4),
                    rt::sx(__t5),
                ],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __a = ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0xc /* EFFANIM_WORK::mFrame_num */);
        let __v = m.r_u32(pHead.wrapping_add(0xc /* EFFANIM_DATA::mFrame_num */));
        m.w_u32(__a, __v);
    }
    {
        let __a = ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0x10 /* EFFANIM_WORK::mpFrame */);
        let __v =
            pData.wrapping_add(m.r_u32(pHead.wrapping_add(0x10 /* EFFANIM_DATA::mFrame_ofs */)));
        m.w_u32(__a, __v);
    }
    j = 0u32;
    'l0: loop {
        m.step();
        if !(j < m.r_u32(
            ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
                .wrapping_add(0xc /* EFFANIM_WORK::mFrame_num */),
        )) {
            break;
        }
        {
            let __t6 = (m.r_u32(
                ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
                    .wrapping_add(0x10 /* EFFANIM_WORK::mpFrame */),
            ))
            .wrapping_add(j.wrapping_mul(4));
            {
                let __a = __t6;
                let __v = (m.r_u32(__t6)).wrapping_add((pData as u32));
                m.w_u32(__a, __v);
            }
        }
        j = j.wrapping_add(1u32);
    }
    m.w_u32(
        ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0x18 /* EFFANIM_WORK::m18 */),
        0u32,
    );
    {
        let __a = ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0x14 /* EFFANIM_WORK::mSeq_num */);
        let __v = m.r_u32(pHead.wrapping_add(4 /* EFFANIM_DATA::mSeq_num */));
        m.w_u32(__a, __v);
    }
    m.w_u32(
        ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0x24 /* EFFANIM_WORK::m24 */),
        0u32,
    );
    m.w_u32(
        ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0x20 /* EFFANIM_WORK::m20 */),
        0u32,
    );
    m.w_u32(
        ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0x1c /* EFFANIM_WORK::m1c */),
        0u32,
    );
    m.w_u32(
        ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(0x28 /* EFFANIM_WORK::mSeq_max */),
        (seq_max as u32),
    );
    m.w_u32(
        ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
            .wrapping_add(8 /* EFFANIM_WORK::mTex_no */),
        (tex_no as u32),
    );
    tex0 = {
        let __a = (m.r_u32(
            ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
                .wrapping_add(4 /* EFFANIM_WORK::mpTex */),
        ))
        .wrapping_add(
            ((m.r_u32(
                ((this/* classEFFANIM::mWk */).wrapping_add(i.wrapping_mul(0x2c)))
                    .wrapping_add(8 /* EFFANIM_WORK::mTex_no */),
            ))
            .wrapping_mul(3u32))
            .wrapping_mul(8),
        );
        m.r_u64(__a)
    };
    pClut = (pData.wrapping_add(m.r_u32(pHead.wrapping_add(0x40 /* EFFANIM_DATA::mClut_ofs */))))
        .wrapping_add(0x20);
    dbp = ((tex0.wrapping_shr(37u32) & 0x3fffu64) as u32);
    dpsm = ((tex0.wrapping_shr(51u32) & 63u64) as u32);
    if ((tex0.wrapping_shr(20u32) & 63u64) == 19u64) {
        w = 16u32;
        h = 16u32;
    } else {
        w = 8u32;
        h = 2u32;
    }
    let _ = {
        let __t7: u32 = 0x5688d0u32;
        let __t8: i16 = (dbp as i16);
        let __t9: i16 = 1i16;
        let __t10: i16 = (dpsm as i16);
        let __t11: i16 = 0i16;
        let __t12: i16 = 0i16;
        let __t13: i16 = (w as i16);
        let __t14: i16 = (h as i16);
        (m.call(
            0x1014e0,
            &[
                rt::sx(__t7),
                __t8 as i64 as u64,
                __t9 as i64 as u64,
                __t10 as i64 as u64,
                __t11 as i64 as u64,
                __t12 as i64 as u64,
                __t13 as i64 as u64,
                __t14 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t15: i32 = 0i32;
        (m.call(0x10ef60, &[__t15 as i64 as u64], &[]).0 as i32)
    };
    let _ = {
        let __t16: u32 = 0x5688d0u32;
        let __t17: u32 = pClut;
        (m.call(0x1016c8, &[rt::sx(__t16), rt::sx(__t17)], &[]).0 as i32)
    };
    let _ = {
        let __t18: i32 = 0i32;
        let __t19: i32 = 0i32;
        (m.call(0x1011c8, &[__t18 as i64 as u64, __t19 as i64 as u64], &[])
            .0 as i32)
    };
    return 1u32;
}

pub(super) fn run_3e5340(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(load_3e5340_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u8,
            rt_arg(int, 4) as u8,
            rt_arg(int, 5) as u8,
        ) as u32),
        Ps2F32::ZERO,
    )
}
