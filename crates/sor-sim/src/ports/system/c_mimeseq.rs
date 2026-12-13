//! Draft translations of `c_mimeseq` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classMIMESEQ::init` at `0x31c4a0` (356 bytes), from `c_mimeseq/31c4a0_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_31c4a0(g: &mut dyn Guest, this: u32, pFile_data: u32, pModel: u32) {
    let mut m = Mem::new(g);
    init_31c4a0_body(&mut m, this, pFile_data, pModel)
}

fn init_31c4a0_body(m: &mut Mem<'_>, this: u32, mut pFile_data: u32, mut pModel: u32) {
    let mut pParts: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    let mut i: u32 = 0u32;
    m.w_u8(this.wrapping_add(off!(classMIMESEQ, mSeq_no)), 0u8);
    m.w_u32(this.wrapping_add(off!(classMIMESEQ, mpModel)), pModel);
    m.w_u32(this.wrapping_add(off!(classMIMESEQ, mpData)), pFile_data);
    m.w_u32(this.wrapping_add(0x18 /* classMIMESEQ::m18 */), 0u32);
    m.w_u8(this.wrapping_add(off!(classMIMESEQ, mMode)), 0u8);
    m.w_i32(
        this.wrapping_add(0x20 /* classMIMESEQ::mParts_no */),
        (-1i32),
    );
    m.w_i32(this.wrapping_add(0x24 /* classMIMESEQ::mEye_no */), (-1i32));
    m.w_u32(this.wrapping_add(off!(classMIMESEQ, mTotal_length)), 0u32);
    m.w_u32(this /* classMIMESEQ::m0 */, 0u32);
    m.w_u32(this.wrapping_add(4 /* classMIMESEQ::m4 */), 0u32);
    m.w_f32(
        this.wrapping_add(8 /* classMIMESEQ::m8 */),
        Ps2F32::from_bits(0x3f800000), /* 1.0 */
    );
    m.w_u32(this.wrapping_add(0xc /* classMIMESEQ::mc */), 0u32);
    m.w_u32(this.wrapping_add(0x74 /* classMIMESEQ::mReq */), 0u32);
    m.w_u32(this.wrapping_add(0x78 /* classMIMESEQ::mReq_on */), 1u32);
    if ((pFile_data as u32) == 0u32) {
        return;
    }
    if ((m.r_u32(this.wrapping_add(off!(classMIMESEQ, mpData))) as u32) != 0u32) {
        if (((({
            let __a = m.r_u32(this.wrapping_add(off!(classMIMESEQ, mpData)));
            m.r_u8(__a)
        } as i32)
            == 70i32)
            && (({
                let __a = (m.r_u32(this.wrapping_add(off!(classMIMESEQ, mpData)))).wrapping_add(1);
                m.r_u8(__a)
            } as i32)
                == 67i32))
            && (({
                let __a = (m.r_u32(this.wrapping_add(off!(classMIMESEQ, mpData)))).wrapping_add(2);
                m.r_u8(__a)
            } as i32)
                == 69i32))
        {
            m.w_u8(this.wrapping_add(off!(classMIMESEQ, mMode)), 1u8);
            pMod = {
                let __a = (m.r_u32(this.wrapping_add(off!(classMIMESEQ, mpModel))))
                    .wrapping_add(off!(classMODEL_BASE, mpMod));
                m.r_u32(__a)
            };
            i = 0u32;
            'l0: loop {
                m.step();
                if !(i < (m.r_u16(pMod.wrapping_add(off!(MOD_HEAD, Parts_num))) as u32)) {
                    break;
                }
                pParts = (pMod.wrapping_add(off!(MOD_HEAD, Parts_tbl)))
                    .wrapping_add(i.wrapping_mul(0x50));
                if ((({
                    let __a = (m.r_u32(pParts.wrapping_add(off!(MOD_PARTS_TBL, pGroup_tbl))))
                        .wrapping_add(off!(MOD_GROUP_TBL, ppShape));
                    m.r_u32(__a)
                } != 0)
                    && ({
                        let __a = ({
                            let __a = (m
                                .r_u32(pParts.wrapping_add(off!(MOD_PARTS_TBL, pGroup_tbl))))
                            .wrapping_add(off!(MOD_GROUP_TBL, ppShape));
                            m.r_u32(__a)
                        })
                        .wrapping_sub(8);
                        m.r_u32(__a)
                    } != 0))
                    && (((m.r_u8(pParts.wrapping_add(off!(MOD_PARTS_TBL, Unit_bit))) as i32)
                        & 4i32)
                        != 0))
                {
                    break 'l0;
                }
                i = i.wrapping_add(1u32);
            }
            if (i == (m.r_u16(pMod.wrapping_add(off!(MOD_HEAD, Parts_num))) as u32)) {
                i = 0xffffffffu32;
            } else {
                {
                    let __t1: u32 = 0x4a10f0u32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            m.w_i32(
                this.wrapping_add(0x20 /* classMIMESEQ::mParts_no */),
                (i as i32),
            );
            {
                let __a = this.wrapping_add(0x24 /* classMIMESEQ::mEye_no */);
                let __v = {
                    let __t2: u32 = this;
                    (m.call(0x31b390, &[rt::sx(__t2)], &[]).0 as i32)
                };
                m.w_i32(__a, __v);
            }
        }
        m.w_u8(this.wrapping_add(0x7c /* classMIMESEQ::mActive */), 1u8);
    }
    {
        let __t3: u32 = this;
        {
            let _ = m.call(0x31b460, &[rt::sx(__t3)], &[]);
        }
    };
    {
        let __t4: u32 = this;
        let __t5: u32 = 0u32;
        {
            let _ = m.call(0x31b940, &[rt::sx(__t4), rt::sx(__t5)], &[]);
        }
    };
    m.w_u32(this.wrapping_add(0x28 /* classMIMESEQ::mEye_flag */), 1u32);
}

pub(super) fn run_31c4a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_31c4a0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::MOD_GROUP_TBL, ppShape) == 0x18);
    assert!(core::mem::offset_of!(sor_types::MOD_HEAD, Parts_num) == 0x0);
    assert!(core::mem::offset_of!(sor_types::MOD_HEAD, Parts_tbl) == 0x10);
    assert!(core::mem::offset_of!(sor_types::MOD_PARTS_TBL, Unit_bit) == 0x18);
    assert!(core::mem::offset_of!(sor_types::MOD_PARTS_TBL, pGroup_tbl) == 0x20);
    assert!(core::mem::offset_of!(sor_types::classMIMESEQ, mMode) == 0x1d);
    assert!(core::mem::offset_of!(sor_types::classMIMESEQ, mSeq_no) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::classMIMESEQ, mTotal_length) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::classMIMESEQ, mpData) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classMIMESEQ, mpModel) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classMODEL_BASE, mpMod) == 0x78);
};
