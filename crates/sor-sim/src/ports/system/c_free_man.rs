//! Draft translations of `c_free_man` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classFREE_MAN::free_mem_load` at `0x2f0450` (372 bytes), from `c_free_man/2f0450_free_mem_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn free_mem_load_2f0450(g: &mut dyn Guest, this: u32, file_id: i32, pFn: u32, wait: u8) -> u32 {
    let mut m = Mem::new(g);
    free_mem_load_2f0450_body(&mut m, this, file_id, pFn, wait)
}

fn free_mem_load_2f0450_body(
    m: &mut Mem<'_>,
    this: u32,
    mut file_id: i32,
    mut pFn: u32,
    mut wait: u8,
) -> u32 {
    let mut pStack: u32 = 0u32;
    pStack = {
        let __t1: u32 = this;
        let __t2: i32 = file_id;
        free_mem_load_2f0450__free_man_get_free_adrs(m, __t1, __t2)
    };
    if (pStack != 0) {
        if ((({
            let __t3: u32 = this;
            let __t4: i32 = file_id;
            free_mem_load_2f0450__free_man_get_free_status(m, __t3, __t4)
        } as i8) as i32)
            == 0i32)
        {
            let _ = {
                let __t5: u32 = this;
                let __t6: i32 = file_id;
                free_mem_load_2f0450__free_man_set_free_status(m, __t5, __t6)
            };
            {
                let __t7: i32 = file_id;
                let __t8: u32 = pStack;
                let __t9: u32 = 0u32;
                let __t12: u32 = ({
                    let __t10: u32 = this;
                    let __t11: i32 = file_id;
                    free_mem_load_2f0450__free_man_get_free_size(m, __t10, __t11)
                } as u32)
                    .wrapping_shr(11u32);
                let __t13: u32 = pFn;
                let __t14: u8 = wait;
                {
                    let _ = m.call(
                        0x281c30,
                        &[
                            __t7 as i64 as u64,
                            rt::sx(__t8),
                            rt::sx(__t9),
                            rt::sx(__t12),
                            rt::sx(__t13),
                            __t14 as u64,
                        ],
                        &[],
                    );
                }
            };
        } else {
            pStack = 0x0u32;
        }
    }
    return pStack;
}

fn free_mem_load_2f0450__free_man_set_free_status(m: &mut Mem<'_>, this: u32, mut id: i32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut i: i32 = 0i32;
    ret = (-1i32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < (m.r_u8(this.wrapping_add(0x200 /* classFREE_MAN::m200 */)) as i32)) {
            break;
        }
        if (id
            == m.r_i32(
                ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(4 /* FREE_ENTRY::m4 */),
            ))
        {
            ret = (m.r_i8(
                ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(0xc /* FREE_ENTRY::mc */),
            ) as i32);
            if (ret == 0i32) {
                m.w_i8(
                    ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                        .wrapping_add(0xc /* FREE_ENTRY::mc */),
                    1i8,
                );
                ret = 1i32;
            }
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    return ret;
}

fn free_mem_load_2f0450__free_man_get_free_status(m: &mut Mem<'_>, this: u32, mut id: i32) -> i32 {
    let mut i: i32 = 0i32;
    let mut ret: i32 = 0i32;
    ret = (-1i32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < (m.r_u8(this.wrapping_add(0x200 /* classFREE_MAN::m200 */)) as i32)) {
            break;
        }
        if (id
            == m.r_i32(
                ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(4 /* FREE_ENTRY::m4 */),
            ))
        {
            ret = (m.r_i8(
                ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(0xc /* FREE_ENTRY::mc */),
            ) as i32);
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    return ret;
}

fn free_mem_load_2f0450__free_man_get_free_size(m: &mut Mem<'_>, this: u32, mut id: i32) -> i32 {
    let mut i: i32 = 0i32;
    let mut ret: i32 = 0i32;
    ret = 0i32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < (m.r_u8(this.wrapping_add(0x200 /* classFREE_MAN::m200 */)) as i32)) {
            break;
        }
        if (id
            == m.r_i32(
                ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(4 /* FREE_ENTRY::m4 */),
            ))
        {
            ret = m.r_i32(
                ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(8 /* FREE_ENTRY::m8 */),
            );
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    return ret;
}

fn free_mem_load_2f0450__free_man_get_free_adrs(m: &mut Mem<'_>, this: u32, mut id: i32) -> u32 {
    let mut ret: u32 = 0u32;
    let mut i: i32 = 0i32;
    ret = 0x0u32;
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < (m.r_u8(this.wrapping_add(0x200 /* classFREE_MAN::m200 */)) as i32)) {
            break;
        }
        if (id
            == m.r_i32(
                ((this/* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)))
                    .wrapping_add(4 /* FREE_ENTRY::m4 */),
            ))
        {
            ret = m.r_u32((this /* classFREE_MAN::m0 */).wrapping_add((i as u32).wrapping_mul(0x10)) /* FREE_ENTRY::m0 */);
            break 'l0;
        }
        i = i.wrapping_add(1i32);
    }
    return ret;
}

pub(super) fn run_2f0450(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(free_mem_load_2f0450_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u8,
        ) as u32),
        Ps2F32::ZERO,
    )
}
