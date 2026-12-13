//! `c_world_route` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classWORLD_ROUTE::area_rect_suspend_set` at `0x2976d0` (292 bytes), from `c_world_route/2976d0_area_rect_suspend_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area_rect_suspend_set_2976d0(g: &mut dyn Guest, this: u32, flag: i32, area_no: i32, pos: u32, rot: i32, rad0: u32, rad1: u32) -> i32 {
    let mut m = Mem::new(g);
    area_rect_suspend_set_2976d0_body(&mut m, this, flag, area_no, pos, rot, rad0, rad1)
}

fn area_rect_suspend_set_2976d0_body(m: &mut Mem<'_>, this: u32, mut flag: i32, mut area_no: i32, mut pos: u32, mut rot: i32, mut rad0: u32, mut rad1: u32) -> i32 {
    let fp = m.enter(0x60);
    let mut tmp: Ps2F32 = Ps2F32::ZERO;
    {
        let __t1: u32 = (fp + 0);
        let __t2: i16 = (rot as i16);
        {
        let _ = m.call(0x133230, &[rt::sx(__t1), __t2 as i64 as u64], &[]);
    }
    };
    {
        let __t3: u32 = (fp + 0);
        let __t4: u32 = (fp + 0);
        let __t5: u32 = pos;
        {
        let _ = m.call(0x103280, &[rt::sx(__t3), rt::sx(__t4), rt::sx(__t5)], &[]);
    }
    };
    {
        let __t6: u32 = (fp + 0x40);
        let __t7: u32 = (fp + 0);
        let __t8: u32 = rad0;
        {
        let _ = m.call(0x103000, &[rt::sx(__t6), rt::sx(__t7), rt::sx(__t8)], &[]);
    }
    };
    {
        let __t9: u32 = (fp + 0x50);
        let __t10: u32 = (fp + 0);
        let __t11: u32 = rad1;
        {
        let _ = m.call(0x103000, &[rt::sx(__t9), rt::sx(__t10), rt::sx(__t11)], &[]);
    }
    };
    if !((m.r_f32((fp + 0x40))).ps2_le(m.r_f32((fp + 0x50)))) {
        tmp = m.r_f32((fp + 0x40));
        {
            let __a = (fp + 0x40);
            let __v = m.r_u32((fp + 0x50));
            m.w_u32(__a, __v);
        }
        m.w_f32((fp + 0x50), tmp);
    }
    if !((m.r_f32((fp + 0x40).wrapping_add(4))).ps2_le(m.r_f32((fp + 0x50).wrapping_add(4)))) {
        tmp = m.r_f32((fp + 0x40).wrapping_add(4));
        {
            let __a = (fp + 0x40).wrapping_add(4);
            let __v = m.r_u32((fp + 0x50).wrapping_add(4));
            m.w_u32(__a, __v);
        }
        m.w_f32((fp + 0x50).wrapping_add(4), tmp);
    }
    if !((m.r_f32((fp + 0x40).wrapping_add(8))).ps2_le(m.r_f32((fp + 0x50).wrapping_add(8)))) {
        tmp = m.r_f32((fp + 0x40).wrapping_add(8));
        {
            let __a = (fp + 0x40).wrapping_add(8);
            let __v = m.r_u32((fp + 0x50).wrapping_add(8));
            m.w_u32(__a, __v);
        }
        m.w_f32((fp + 0x50).wrapping_add(8), tmp);
    }
    {
        let __r = {
        let __t12: u32 = this;
        let __t13: i32 = flag;
        let __t14: i32 = area_no;
        let __t15: u32 = (fp + 0x40);
        let __t16: u32 = (fp + 0x50);
        (m.call(0x297900, &[rt::sx(__t12), __t13 as i64 as u64, __t14 as i64 as u64, rt::sx(__t15), rt::sx(__t16)], &[]).0 as i32)
    };
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_2976d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(area_rect_suspend_set_2976d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i32, rt_arg(int, 2) as i32, rt_arg(int, 3) as u32, rt_arg(int, 4) as i32, rt_arg(int, 5) as u32, rt_arg(int, 6) as u32) as u32), Ps2F32::ZERO)
}


/// `classWORLD_ROUTE::area_rect_suspend_set` at `0x297800` (248 bytes), from `c_world_route/297800_area_rect_suspend_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area_rect_suspend_set_297800(g: &mut dyn Guest, this: u32, flag: i32, area_no: i32, mat: u32, rad0: u32, rad1: u32) -> i32 {
    let mut m = Mem::new(g);
    area_rect_suspend_set_297800_body(&mut m, this, flag, area_no, mat, rad0, rad1)
}

fn area_rect_suspend_set_297800_body(m: &mut Mem<'_>, this: u32, mut flag: i32, mut area_no: i32, mut mat: u32, mut rad0: u32, mut rad1: u32) -> i32 {
    let fp = m.enter(0x20);
    let mut tmp: Ps2F32 = Ps2F32::ZERO;
    {
        let __t1: u32 = (fp + 0);
        let __t2: u32 = mat;
        let __t3: u32 = rad0;
        {
        let _ = m.call(0x103000, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)], &[]);
    }
    };
    {
        let __t4: u32 = (fp + 0x10);
        let __t5: u32 = mat;
        let __t6: u32 = rad1;
        {
        let _ = m.call(0x103000, &[rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[]);
    }
    };
    if !((m.r_f32((fp + 0))).ps2_le(m.r_f32((fp + 0x10)))) {
        tmp = m.r_f32((fp + 0));
        {
            let __a = (fp + 0);
            let __v = m.r_u32((fp + 0x10));
            m.w_u32(__a, __v);
        }
        m.w_f32((fp + 0x10), tmp);
    }
    if !((m.r_f32((fp + 0).wrapping_add(4))).ps2_le(m.r_f32((fp + 0x10).wrapping_add(4)))) {
        tmp = m.r_f32((fp + 0).wrapping_add(4));
        {
            let __a = (fp + 0).wrapping_add(4);
            let __v = m.r_u32((fp + 0x10).wrapping_add(4));
            m.w_u32(__a, __v);
        }
        m.w_f32((fp + 0x10).wrapping_add(4), tmp);
    }
    if !((m.r_f32((fp + 0).wrapping_add(8))).ps2_le(m.r_f32((fp + 0x10).wrapping_add(8)))) {
        tmp = m.r_f32((fp + 0).wrapping_add(8));
        {
            let __a = (fp + 0).wrapping_add(8);
            let __v = m.r_u32((fp + 0x10).wrapping_add(8));
            m.w_u32(__a, __v);
        }
        m.w_f32((fp + 0x10).wrapping_add(8), tmp);
    }
    {
        let __r = {
        let __t7: u32 = this;
        let __t8: i32 = flag;
        let __t9: i32 = area_no;
        let __t10: u32 = (fp + 0);
        let __t11: u32 = (fp + 0x10);
        (m.call(0x297900, &[rt::sx(__t7), __t8 as i64 as u64, __t9 as i64 as u64, rt::sx(__t10), rt::sx(__t11)], &[]).0 as i32)
    };
        m.leave(fp);
        return __r;
    }
}

pub(super) fn run_297800(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(area_rect_suspend_set_297800_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i32, rt_arg(int, 2) as i32, rt_arg(int, 3) as u32, rt_arg(int, 4) as u32, rt_arg(int, 5) as u32) as u32), Ps2F32::ZERO)
}

