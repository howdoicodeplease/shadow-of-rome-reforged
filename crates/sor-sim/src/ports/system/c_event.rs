//! Draft translations of `c_event` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classEVENT::ev_focus_set` at `0x2a81b0` (292 bytes), from `c_event/2a81b0_ev_focus_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn ev_focus_set_2a81b0(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    ev_focus_set_2a81b0_body(&mut m, this)
}

fn ev_focus_set_2a81b0_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut type_: u8 = 0u8;
    let mut near: i32 = 0i32;
    let mut far: i32 = 0i32;
    let mut pFocus: u32 = 0u32;
    {
        let __a = this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */);
        let __v = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(1);
        m.w_u32(__a, __v);
    }
    type_ = {
        let __a = m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */));
        m.r_u8(__a)
    };
    {
        let __a = this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */);
        let __v = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(1);
        m.w_u32(__a, __v);
    }
    near = (((({
        let __a = m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */));
        m.r_u8(__a)
    } as i32)
        | ({
            let __a = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(1);
            m.r_u8(__a)
        } as i32)
            .wrapping_shl(8u32))
        | ({
            let __a = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(2);
            m.r_u8(__a)
        } as i32)
            .wrapping_shl(16u32))
        | ({
            let __a = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(3);
            m.r_u8(__a)
        } as i32)
            .wrapping_shl(24u32));
    {
        let __a = this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */);
        let __v = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(4);
        m.w_u32(__a, __v);
    }
    far = (((({
        let __a = m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */));
        m.r_u8(__a)
    } as i32)
        | ({
            let __a = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(1);
            m.r_u8(__a)
        } as i32)
            .wrapping_shl(8u32))
        | ({
            let __a = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(2);
            m.r_u8(__a)
        } as i32)
            .wrapping_shl(16u32))
        | ({
            let __a = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(3);
            m.r_u8(__a)
        } as i32)
            .wrapping_shl(24u32));
    {
        let __a = this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */);
        let __v = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(4);
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(this.wrapping_add(0x284 /* classEVENT::m284 */)) & 0x802u32) == 0u32) {
        pFocus = {
            let __t1: u32 = 0x547280u32;
            let __t2: i32 = 3i32;
            let __t3: u32 = 0x0u32;
            (m.call(
                0x2e6320,
                &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
                &[],
            )
            .0 as u32)
        };
        if ((pFocus as u32) == 0u32) {
            pFocus = {
                let __t4: u32 = 0x547280u32;
                let __t5: i32 = 3i32;
                let __t6: bool = true;
                (m.call(
                    0x2e6170,
                    &[rt::sx(__t4), __t5 as i64 as u64, __t6 as u64],
                    &[],
                )
                .0 as u32)
            };
        }
        m.w_f32(
            pFocus.wrapping_add(0x10 /* SCREFC_FOCUS::mNear */),
            Ps2F32::from_i32(near as i32),
        );
        m.w_f32(
            pFocus.wrapping_add(0x14 /* SCREFC_FOCUS::mFar */),
            Ps2F32::from_i32(far as i32),
        );
        m.w_u32(
            pFocus.wrapping_add(0x18 /* SCREFC_FOCUS::mType */),
            (type_ as u32),
        );
        m.w_u32(
            pFocus.wrapping_add(0x1c /* SCREFC_FOCUS::mColor */),
            0x80808080u32,
        );
        m.w_u8(pFocus.wrapping_add(3 /* SCREFC_FOCUS::mOn */), 1u8);
    }
    return 1i32;
}

pub(super) fn run_2a81b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            ev_focus_set_2a81b0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}

/// `classEVENT::ev_cross_fade` at `0x2a9bc0` (180 bytes), from `c_event/2a9bc0_ev_cross_fade.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn ev_cross_fade_2a9bc0(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    ev_cross_fade_2a9bc0_body(&mut m, this)
}

fn ev_cross_fade_2a9bc0_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut a: i32 = 0i32;
    let mut b: i32 = 0i32;
    let mut h: u32 = 0u32;
    {
        let __a = this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */);
        let __v = (m.r_u32(this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */))).wrapping_add(1);
        m.w_u32(__a, __v);
    }
    a = ({
        let __a = {
            let __t1 = this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */);
            let __t2: u32 = m.r_u32(__t1);
            {
                let __a = __t1;
                let __v = (m.r_u32(__t1)).wrapping_add(1);
                m.w_u32(__a, __v);
            }
            __t2
        };
        m.r_u8(__a)
    } as i32);
    b = ({
        let __a = {
            let __t3 = this.wrapping_add(0x2b0 /* classEVENT::mp2b0 */);
            let __t4: u32 = m.r_u32(__t3);
            {
                let __a = __t3;
                let __v = (m.r_u32(__t3)).wrapping_add(1);
                m.w_u32(__a, __v);
            }
            __t4
        };
        m.r_u8(__a)
    } as i32);
    h = {
        let __t5: u32 = 0x547280u32;
        let __t6: i32 = 20i32;
        let __t7: u32 = 0x0u32;
        (m.call(
            0x2e6320,
            &[rt::sx(__t5), __t6 as i64 as u64, rt::sx(__t7)],
            &[],
        )
        .0 as u32)
    };
    if ((h as u32) == 0u32) {
        h = {
            let __t8: u32 = 0x547280u32;
            let __t9: i32 = 20i32;
            let __t10: bool = true;
            (m.call(
                0x2e6170,
                &[rt::sx(__t8), __t9 as i64 as u64, __t10 as u64],
                &[],
            )
            .0 as u32)
        };
        if ((h as u32) == 0u32) {
            return 1i32;
        }
    }
    m.w_i32(h.wrapping_add(0x1c /* SCREFC_WORK::m1c */), 1i32);
    m.w_i32(
        h.wrapping_add(0x10 /* SCREFC_WORK::m10 */),
        ((a as u8) as i32),
    );
    if (b != 0i32) {
        m.w_i32(
            h.wrapping_add(0x14 /* SCREFC_WORK::m14 */),
            ((b as u8) as i32).wrapping_shl(24u32),
        );
    }
    return 1i32;
}

pub(super) fn run_2a9bc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            ev_cross_fade_2a9bc0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32)
                as u32,
        ),
        Ps2F32::ZERO,
    )
}
