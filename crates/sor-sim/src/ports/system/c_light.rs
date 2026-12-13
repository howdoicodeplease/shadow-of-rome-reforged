//! Draft translations of `c_light` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classLIGHT::set_data` at `0x226700` (636 bytes), from `c_light/226700_set_data.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_data_226700(g: &mut dyn Guest, this: u32, pBuf: u32) {
    let mut m = Mem::new(g);
    set_data_226700_body(&mut m, this, pBuf)
}

fn set_data_226700_body(m: &mut Mem<'_>, this: u32, mut pBuf: u32) {
    let mut pHead: u32 = 0u32;
    let mut pL: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut pL_2: u32 = 0u32;
    let mut i_2: u32 = 0u32;
    let mut pGrid: u32 = 0u32;
    let mut n: u32 = 0u32;
    let mut i_3: u32 = 0u32;
    let mut pL_3: u32 = 0u32;
    let mut j: u32 = 0u32;
    let mut pT: u32 = 0u32;
    let mut i_4: u32 = 0u32;
    let mut pL_4: u32 = 0u32;
    let mut i_5: u32 = 0u32;
    let mut pE: u32 = 0u32;
    let mut flag: u8 = 0u8;
    pHead = pBuf;
    if (m.r_i32(pHead /* LIGHT_HEAD::mMagic */) != 0x54494ci32) {
        let _ = {
            let __t1: u32 = 0x49f200u32;
            (m.call(0x126f60, &[rt::sx(__t1)], &[]).0 as i32)
        };
        return;
    }
    if (((m.r_u16(pHead.wrapping_add(4 /* LIGHT_HEAD::mVer */)) as i32) != 9i32)
        && ((m.r_u16(pHead.wrapping_add(4 /* LIGHT_HEAD::mVer */)) as i32) != 10i32))
    {
        let _ = {
            let __t2: u32 = 0x49f230u32;
            (m.call(0x126f60, &[rt::sx(__t2)], &[]).0 as i32)
        };
        return;
    }
    m.w_u32(this.wrapping_add(off!(classLIGHT, mpData)), pHead);
    {
        let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
            .wrapping_add(8 /* LIGHT_HEAD::mpGrid */);
        let __v = pBuf.wrapping_add(
            (({
                let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
                    .wrapping_add(8 /* LIGHT_HEAD::mpGrid */);
                m.r_u32(__a)
            } as i32) as u32),
        );
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
            .wrapping_add(0xc /* LIGHT_HEAD::mpTbl */);
        let __v = pBuf.wrapping_add(
            (({
                let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
                    .wrapping_add(0xc /* LIGHT_HEAD::mpTbl */);
                m.r_u32(__a)
            } as i32) as u32),
        );
        m.w_u32(__a, __v);
    }
    {
        let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
            .wrapping_add(0x10 /* LIGHT_HEAD::mp10 */);
        let __v = pBuf.wrapping_add(
            (({
                let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
                    .wrapping_add(0x10 /* LIGHT_HEAD::mp10 */);
                m.r_u32(__a)
            } as i32) as u32),
        );
        m.w_u32(__a, __v);
    }
    {
        pL = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
            .wrapping_add(0x14 /* LIGHT_HEAD::mList */);
        i = 0u32;
        'l0: loop {
            m.step();
            if !(i < m.r_u32(pL /* LIGHT_LIST::mNum */)) {
                break;
            }
            {
                let __a =
                    (pL.wrapping_add(4 /* LIGHT_LIST::mpEntry */)).wrapping_add(i.wrapping_mul(4));
                let __v = pBuf.wrapping_add(
                    ((m.r_u32(
                        (pL.wrapping_add(4 /* LIGHT_LIST::mpEntry */))
                            .wrapping_add(i.wrapping_mul(4)),
                    ) as i32) as u32),
                );
                m.w_u32(__a, __v);
            }
            i = i.wrapping_add(1u32);
        }
    }
    if ((m.r_u16(pHead.wrapping_add(4 /* LIGHT_HEAD::mVer */)) as i32) == 9i32) {
        pL_2 = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
            .wrapping_add(0x14 /* LIGHT_HEAD::mList */);
        i_2 = 0u32;
        'l0: loop {
            m.step();
            if !(i_2 < m.r_u32(pL_2 /* LIGHT_LIST::mNum */)) {
                break;
            }
            {
                let __a = m.r_u32((pL_2.wrapping_add(4 /* LIGHT_LIST::mpEntry */)).wrapping_add(i_2.wrapping_mul(4))) /* LIGHT_ENTRY::mGroup */;
                let __v = (31u8 as u8);
                let __o = m.r_u8(__a);
                m.w_u8(__a, (__o & !(0x1fu8 << 3)) | ((__v & 0x1fu8) << 3));
            }
            i_2 = i_2.wrapping_add(1u32);
        }
    }
    {
        pGrid = {
            let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
                .wrapping_add(8 /* LIGHT_HEAD::mpGrid */);
            m.r_u32(__a)
        };
        n = ((m.r_i32(pGrid.wrapping_add(0x10 /* LIGHT_GRID::mW */)))
            .wrapping_mul(m.r_i32(pGrid.wrapping_add(0x14 /* LIGHT_GRID::mH */)))
            as u32);
        i_3 = 0u32;
        'l0: loop {
            m.step();
            if !(i_3 < n) {
                break;
            }
            {
                let __a = (pGrid.wrapping_add(0x18 /* LIGHT_GRID::mpCell */))
                    .wrapping_add(i_3.wrapping_mul(4));
                let __v = pBuf.wrapping_add(
                    ((m.r_u32(
                        (pGrid.wrapping_add(0x18 /* LIGHT_GRID::mpCell */))
                            .wrapping_add(i_3.wrapping_mul(4)),
                    ) as i32) as u32),
                );
                m.w_u32(__a, __v);
            }
            {
                pL_3 = m.r_u32(
                    (pGrid.wrapping_add(0x18 /* LIGHT_GRID::mpCell */))
                        .wrapping_add(i_3.wrapping_mul(4)),
                );
                j = 0u32;
                'l1: loop {
                    m.step();
                    if !(j < m.r_u32(pL_3 /* LIGHT_LIST::mNum */)) {
                        break;
                    }
                    {
                        let __a = (pL_3.wrapping_add(4 /* LIGHT_LIST::mpEntry */))
                            .wrapping_add(j.wrapping_mul(4));
                        let __v = pBuf.wrapping_add(
                            ((m.r_u32(
                                (pL_3.wrapping_add(4 /* LIGHT_LIST::mpEntry */))
                                    .wrapping_add(j.wrapping_mul(4)),
                            ) as i32) as u32),
                        );
                        m.w_u32(__a, __v);
                    }
                    j = j.wrapping_add(1u32);
                }
            }
            i_3 = i_3.wrapping_add(1u32);
        }
    }
    {
        pT = {
            let __a = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
                .wrapping_add(0xc /* LIGHT_HEAD::mpTbl */);
            m.r_u32(__a)
        };
        i_4 = 0u32;
        'l0: loop {
            m.step();
            if !(i_4 < (m.r_u16(pT /* LIGHT_TBL::mNum */) as u32)) {
                break;
            }
            {
                let __a =
                    (pT.wrapping_add(4 /* LIGHT_TBL::mpData */)).wrapping_add(i_4.wrapping_mul(4));
                let __v = pBuf.wrapping_add(
                    ((m.r_u32(
                        (pT.wrapping_add(4 /* LIGHT_TBL::mpData */))
                            .wrapping_add(i_4.wrapping_mul(4)),
                    ) as i32) as u32),
                );
                m.w_u32(__a, __v);
            }
            i_4 = i_4.wrapping_add(1u32);
        }
    }
    m.w_i32(this.wrapping_add(0xc88 /* classLIGHT::mNum */), 0i32);
    {
        pL_4 = (m.r_u32(this.wrapping_add(off!(classLIGHT, mpData))))
            .wrapping_add(0x14 /* LIGHT_HEAD::mList */);
        i_5 = 0u32;
        'l0: loop {
            m.step();
            if !(i_5 < m.r_u32(pL_4 /* LIGHT_LIST::mNum */)) {
                break;
            }
            pE = m.r_u32(
                (pL_4.wrapping_add(4 /* LIGHT_LIST::mpEntry */)).wrapping_add(i_5.wrapping_mul(4)),
            );
            flag = {
                let __a = (m.r_u32(
                    (pL_4.wrapping_add(4 /* LIGHT_LIST::mpEntry */))
                        .wrapping_add(i_5.wrapping_mul(4)),
                ))
                .wrapping_add(1 /* LIGHT_ENTRY::mFlag */);
                m.r_u8(__a)
            };
            if !(((flag as i32) & 1i32) != 0) {
                if (((flag as i32) & 64i32) != 0) {
                    {
                        let __a = (this.wrapping_add(0xc8c /* classLIGHT::mpList */)).wrapping_add(
                            ({
                                let __t3 = this.wrapping_add(0xc88 /* classLIGHT::mNum */);
                                let __t4: i32 = m.r_i32(__t3);
                                {
                                    let __a = __t3;
                                    let __v = (m.r_i32(__t3)).wrapping_add(1i32);
                                    m.w_i32(__a, __v);
                                }
                                __t4
                            } as u32)
                                .wrapping_mul(4),
                        );
                        let __v = pE;
                        m.w_u32(__a, __v);
                    }
                }
                if (m.r_i32(this.wrapping_add(0xc88 /* classLIGHT::mNum */)) == 32i32) {
                    return;
                }
            }
            i_5 = i_5.wrapping_add(1u32);
        }
    }
}

pub(super) fn run_226700(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        set_data_226700_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classLIGHT, mpData) == 0xc84);
};
