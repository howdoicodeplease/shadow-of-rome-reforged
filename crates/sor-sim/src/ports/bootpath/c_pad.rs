//! `c_pad` functions on the boot path (draft from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classPAD::data_read` at `0x12d3c0` (652 bytes), from `c_pad/data_read.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn data_read_12d3c0(g: &mut dyn Guest, this: u32, pPad_work: u32) {
    let mut m = Mem::new(g);
    data_read_12d3c0_body(&mut m, this, pPad_work)
}

fn data_read_12d3c0_body(m: &mut Mem<'_>, this: u32, mut pPad_work: u32) {
    let fp = m.enter(0x100);
    let mut pData: u32 = 0u32;
    let mut read_size: i32 = 0i32;
    let mut on: u32 = 0u32;
    let mut old: u32 = 0u32;
    pData = pPad_work.wrapping_add(off!(PAD_WORK, Data));
    read_size = {
        let __t1: i32 = (m.r_i32((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Socket_no)))).wrapping_shr(2u32);
        let __t2: i32 = (m.r_i32((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Socket_no))) & 3i32);
        let __t3: u32 = (fp + 0);
        (m.call(0x275630, &[__t1 as i64 as u64, __t2 as i64 as u64, rt::sx(__t3)], &[]).0 as i32)
    };
    if (read_size <= 0i32) {
        {
            let __t4: u32 = pData;
            let __t5: i32 = 0i32;
            let __t6: u32 = 36u32;
            {
            let _ = m.call(0x125d58, &[rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6)], &[]);
        }
        };
        {
            let __t7: u32 = pPad_work.wrapping_add(off!(PAD_WORK, Custom));
            let __t8: i32 = 0i32;
            let __t9: u32 = 20u32;
            {
            let _ = m.call(0x125d58, &[rt::sx(__t7), __t8 as i64 as u64, rt::sx(__t9)], &[]);
        }
        };
        m.w_u8((pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Rx)), 128u8);
        m.w_u8((pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ry)), 128u8);
        m.w_u8((pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Lx)), 128u8);
        m.w_u8((pPad_work.wrapping_add(off!(PAD_WORK, Data))).wrapping_add(off!(PAD_DATA, Ly)), 128u8);
        m.leave(fp);
        return;
    }
    on = (((m.r_u8((fp + 0).wrapping_add(3)) as i32).wrapping_shl(8u32) | (m.r_u8((fp + 0).wrapping_add(2)) as i32)) as u32);
    old = m.r_u32(pData.wrapping_add(off!(PAD_DATA, On)));
    on = (on ^ 0xffffu32);
    if (((m.r_u32((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Ability))) & 1u32) != 0) && ((m.r_u32((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Input_attr))) & 1u32) == 0u32)) {
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Rx));
            let __v = m.r_u8((fp + 0).wrapping_add(4));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Ry));
            let __v = m.r_u8((fp + 0).wrapping_add(5));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Lx));
            let __v = m.r_u8((fp + 0).wrapping_add(6));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Ly));
            let __v = m.r_u8((fp + 0).wrapping_add(7));
            m.w_u8(__a, __v);
        }
        if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Rx))) as i32) < 128i32.wrapping_sub((m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32))) {
            on = (on | 0x1000000u32);
        } else {
            if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Rx))) as i32) > (m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32).wrapping_add(128i32)) {
                on = (on | 0x400000u32);
            }
        }
        if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Ry))) as i32) < 128i32.wrapping_sub((m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32))) {
            on = (on | 0x200000u32);
        } else {
            if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Ry))) as i32) > (m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32).wrapping_add(128i32)) {
                on = (on | 0x800000u32);
            }
        }
        if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Lx))) as i32) < 128i32.wrapping_sub((m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32))) {
            on = (on | 0x100000u32);
        } else {
            if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Lx))) as i32) > (m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32).wrapping_add(128i32)) {
                on = (on | 0x40000u32);
            }
        }
        if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Ly))) as i32) < 128i32.wrapping_sub((m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32))) {
            on = (on | 0x20000u32);
        } else {
            if ((m.r_u8(pData.wrapping_add(off!(PAD_DATA, Ly))) as i32) > (m.r_u8((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Analog_cross_free))) as i32).wrapping_add(128i32)) {
                on = (on | 0x80000u32);
            }
        }
    } else {
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Rx)), 128u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Ry)), 128u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Lx)), 128u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Ly)), 128u8);
    }
    if (((m.r_u32((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Ability))) & 4u32) != 0) && ((m.r_u32((pPad_work.wrapping_add(off!(PAD_WORK, Info))).wrapping_add(off!(PAD_INFO, Input_attr))) & 4u32) == 0u32)) {
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Lr));
            let __v = m.r_u8((fp + 0).wrapping_add(8));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Ll));
            let __v = m.r_u8((fp + 0).wrapping_add(9));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Lu));
            let __v = m.r_u8((fp + 0).wrapping_add(0xa));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Ld));
            let __v = m.r_u8((fp + 0).wrapping_add(0xb));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Ru));
            let __v = m.r_u8((fp + 0).wrapping_add(0xc));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Rr));
            let __v = m.r_u8((fp + 0).wrapping_add(0xd));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Rd));
            let __v = m.r_u8((fp + 0).wrapping_add(0xe));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, Rl));
            let __v = m.r_u8((fp + 0).wrapping_add(0xf));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, L1));
            let __v = m.r_u8((fp + 0).wrapping_add(0x10));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, R1));
            let __v = m.r_u8((fp + 0).wrapping_add(0x11));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, L2));
            let __v = m.r_u8((fp + 0).wrapping_add(0x12));
            m.w_u8(__a, __v);
        }
        {
            let __a = pData.wrapping_add(off!(PAD_DATA, R2));
            let __v = m.r_u8((fp + 0).wrapping_add(0x13));
            m.w_u8(__a, __v);
        }
    } else {
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Lr)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Ll)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Lu)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Ld)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Ru)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Rr)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Rd)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, Rl)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, L1)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, R1)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, L2)), 0u8);
        m.w_u8(pData.wrapping_add(off!(PAD_DATA, R2)), 0u8);
    }
    m.w_u32(pData.wrapping_add(off!(PAD_DATA, Trg)), (on & !old));
    m.w_u32(pData.wrapping_add(off!(PAD_DATA, Chg)), (on ^ old));
    m.w_u32(pData.wrapping_add(off!(PAD_DATA, On)), on);
    m.w_u32(pData.wrapping_add(off!(PAD_DATA, Old)), old);
    m.leave(fp);
}

pub(super) fn run_12d3c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        data_read_12d3c0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Chg) == 0xc);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, L1) == 0x20);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, L2) == 0x22);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ld) == 0x1b);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ll) == 0x19);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Lr) == 0x18);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Lu) == 0x1a);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Lx) == 0x16);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ly) == 0x17);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Old) == 0x4);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, On) == 0x0);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, R1) == 0x21);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, R2) == 0x23);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Rd) == 0x1e);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Rl) == 0x1f);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Rr) == 0x1d);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ru) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Rx) == 0x14);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Ry) == 0x15);
    assert!(core::mem::offset_of!(sor_types::PAD_DATA, Trg) == 0x8);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Ability) == 0x8);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Analog_cross_free) == 0x5);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Input_attr) == 0xc);
    assert!(core::mem::offset_of!(sor_types::PAD_INFO, Socket_no) == 0x14);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Custom) == 0xe4);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Data) == 0xc0);
    assert!(core::mem::offset_of!(sor_types::PAD_WORK, Info) == 0x0);
};

