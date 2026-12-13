//! `c_fade_task` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classFADE_TASK::fade_trans02` at `0x21d520` (1736 bytes), from `c_fade_task/21d520_fade_trans02.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn fade_trans02_21d520(g: &mut dyn Guest, this: u32, rgb: u32, alpha: u8, z_prio: u32, ot_prio: u32) {
    let mut m = Mem::new(g);
    fade_trans02_21d520_body(&mut m, this, rgb, alpha, z_prio, ot_prio)
}

fn fade_trans02_21d520_body(m: &mut Mem<'_>, this: u32, mut rgb: u32, mut alpha: u8, mut z_prio: u32, mut ot_prio: u32) {
    let mut pPrim: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut prim_x: u16 = 0u16;
    let mut prim_x0: u16 = 0u16;
    let mut prim_w: u16 = 0u16;
    let mut prim_w0: u16 = 0u16;
    let mut rgba: u32 = 0u32;
    let mut _sx17: i32 = 0i32;
    let mut _sx33: i32 = 0i32;
    if (({
        pPrim = {
            let __t1: u32 = 0x4ea140u32;
            let __t2: u32 = 0x2000u32;
            (m.call(0x1e8f00, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
        };
        let __t3: u32 = pPrim;
        __t3
    } as u32) == 0u32) {
        return;
    }
    rgb = (rgb & 0xffffffu32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !((i < 32i32)) {
            break;
        }
        _sx17 = i.wrapping_mul(14i32);
        prim_w = (rt::div_s32((alpha as i32).wrapping_mul(0x200i32), 128i32) as u16);
        prim_x = (((prim_w as i32).wrapping_add((((rt::div_s32((i.wrapping_add(1i32)).wrapping_mul(160i32), 32i32)).wrapping_sub(80i32) as u16) as i32))).wrapping_sub(0x100i32) as u16);
        prim_x0 = (((prim_w as i32).wrapping_add((((rt::div_s32(i.wrapping_mul(160i32), 32i32)).wrapping_sub(80i32) as u16) as i32))).wrapping_sub(0x100i32) as u16);
        m.w_u32(pPrim /* POLY_G4::mTag */, 0x80000000u32);
        {
            let __a = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            let __v = 0x5030024cu32;
            m.w_u32(__a, __v);
        }
        {
            let __t4 = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            {
                let __a = __t4;
                let __v = (m.r_u32(__t4) | 0x32000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = pPrim.wrapping_add(0xf /* POLY_G4::mf */);
            let __v = 128u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x10 /* POLY_G4::mCol0 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x14 /* POLY_G4::mCol1 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x28 /* POLY_G4::mCol2 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x2c /* POLY_G4::mCol3 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x18 /* POLY_G4::mXy0 */);
            let __v = ((0x7000i32 | (((_sx17 as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x1c /* POLY_G4::mZ0 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x20 /* POLY_G4::mXy1 */);
            let __v = (((((prim_x0 as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | (((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x24 /* POLY_G4::mZ1 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x30 /* POLY_G4::mXy2 */);
            let __v = ((0x7000i32 | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x34 /* POLY_G4::mZ2 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x38 /* POLY_G4::mXy3 */);
            let __v = (((((prim_x as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x3c /* POLY_G4::mZ3 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __t5: u32 = 0x4f0800u32;
            let __t6: u32 = pPrim;
            let __t7: u32 = ot_prio;
            {
            let _ = m.call(0x1378e0, &[rt::sx(__t5), rt::sx(__t6), rt::sx(__t7)], &[]);
        }
        };
        pPrim = pPrim.wrapping_add(0x40);
        prim_w = (rt::u32_from_f32((Ps2F32::from_bits(0x42c80000) /* 100.0 */ - (Ps2F32::from_bits(0x42800000) /* 64.0 */ * {
            let __t8: Ps2F32 = ((Ps2F32::from_bits(0x40490fdb) /* 3.1415927 */ * Ps2F32::from_i32(rt::div_s32((i.wrapping_add(1i32)).wrapping_mul(0x7000i32), 32i32) as i32)) / Ps2F32::from_bits(0x45000000) /* 2048.0 */);
            m.call(0x11f6b0, &[], &[__t8]).1
        }))) as u16);
        prim_w0 = (rt::u32_from_f32((Ps2F32::from_bits(0x42c80000) /* 100.0 */ - (Ps2F32::from_bits(0x42800000) /* 64.0 */ * {
            let __t9: Ps2F32 = ((Ps2F32::from_bits(0x40490fdb) /* 3.1415927 */ * Ps2F32::from_i32(rt::div_s32(i.wrapping_mul(0x7000i32), 32i32) as i32)) / Ps2F32::from_bits(0x45000000) /* 2048.0 */);
            m.call(0x11f6b0, &[], &[__t9]).1
        }))) as u16);
        m.w_u32(pPrim /* POLY_G4::mTag */, 0x80000000u32);
        {
            let __a = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            let __v = 0x5030024cu32;
            m.w_u32(__a, __v);
        }
        {
            let __t10 = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            {
                let __a = __t10;
                let __v = (m.r_u32(__t10) | 0x22000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = pPrim.wrapping_add(0xf /* POLY_G4::mf */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x10 /* POLY_G4::mCol0 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x14 /* POLY_G4::mCol1 */);
            let __v = rgb;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x28 /* POLY_G4::mCol2 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x2c /* POLY_G4::mCol3 */);
            let __v = rgb;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x18 /* POLY_G4::mXy0 */);
            let __v = (((((prim_x0 as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | (((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x1c /* POLY_G4::mZ0 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        _sx17 = i.wrapping_mul(14i32);
        {
            let __a = pPrim.wrapping_add(0x20 /* POLY_G4::mXy1 */);
            let __v = ((((((prim_x0 as i32).wrapping_add((prim_w0 as i32))).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | (((_sx17 as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x24 /* POLY_G4::mZ1 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x30 /* POLY_G4::mXy2 */);
            let __v = (((((prim_x as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x34 /* POLY_G4::mZ2 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x38 /* POLY_G4::mXy3 */);
            let __v = ((((((prim_x as i32).wrapping_add((prim_w as i32))).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x3c /* POLY_G4::mZ3 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __t11: u32 = 0x4f0800u32;
            let __t12: u32 = pPrim;
            let __t13: u32 = ot_prio;
            {
            let _ = m.call(0x1378e0, &[rt::sx(__t11), rt::sx(__t12), rt::sx(__t13)], &[]);
        }
        };
        pPrim = pPrim.wrapping_add(0x40);
        prim_w = (rt::div_s32((alpha as i32).wrapping_mul(0x200i32), 128i32) as u16);
        prim_x = ((0x300i32.wrapping_sub((prim_w as i32))).wrapping_add((((rt::div_s32((i.wrapping_add(1i32)).wrapping_mul(160i32), 32i32)).wrapping_sub(80i32) as u16) as i32)) as u16);
        prim_x0 = ((0x300i32.wrapping_sub((prim_w as i32))).wrapping_add((((rt::div_s32(i.wrapping_mul(160i32), 32i32)).wrapping_sub(80i32) as u16) as i32)) as u16);
        m.w_u32(pPrim /* POLY_G4::mTag */, 0x80000000u32);
        {
            let __a = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            let __v = 0x5030024cu32;
            m.w_u32(__a, __v);
        }
        {
            let __t14 = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            {
                let __a = __t14;
                let __v = (m.r_u32(__t14) | 0x32000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = pPrim.wrapping_add(0xf /* POLY_G4::mf */);
            let __v = 128u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x10 /* POLY_G4::mCol0 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x14 /* POLY_G4::mCol1 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x28 /* POLY_G4::mCol2 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x2c /* POLY_G4::mCol3 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x18 /* POLY_G4::mXy0 */);
            let __v = (((((prim_x0 as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | (((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x1c /* POLY_G4::mZ0 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x20 /* POLY_G4::mXy1 */);
            let __v = ((0x9000i32 | (((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x24 /* POLY_G4::mZ1 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x30 /* POLY_G4::mXy2 */);
            let __v = (((((prim_x as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x34 /* POLY_G4::mZ2 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x38 /* POLY_G4::mXy3 */);
            let __v = ((0x9000i32 | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x3c /* POLY_G4::mZ3 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __t15: u32 = 0x4f0800u32;
            let __t16: u32 = pPrim;
            let __t17: u32 = ot_prio;
            {
            let _ = m.call(0x1378e0, &[rt::sx(__t15), rt::sx(__t16), rt::sx(__t17)], &[]);
        }
        };
        pPrim = pPrim.wrapping_add(0x40);
        prim_w = (rt::u32_from_f32((Ps2F32::from_bits(0x42c80000) /* 100.0 */ + (Ps2F32::from_bits(0x42800000) /* 64.0 */ * {
            let __t18: Ps2F32 = ((Ps2F32::from_bits(0x40490fdb) /* 3.1415927 */ * Ps2F32::from_i32(rt::div_s32((i.wrapping_add(1i32)).wrapping_mul(0x7000i32), 32i32) as i32)) / Ps2F32::from_bits(0x45000000) /* 2048.0 */);
            m.call(0x11f6b0, &[], &[__t18]).1
        }))) as u16);
        prim_w0 = (rt::u32_from_f32((Ps2F32::from_bits(0x42c80000) /* 100.0 */ + (Ps2F32::from_bits(0x42800000) /* 64.0 */ * {
            let __t19: Ps2F32 = ((Ps2F32::from_bits(0x40490fdb) /* 3.1415927 */ * Ps2F32::from_i32(rt::div_s32(i.wrapping_mul(0x7000i32), 32i32) as i32)) / Ps2F32::from_bits(0x45000000) /* 2048.0 */);
            m.call(0x11f6b0, &[], &[__t19]).1
        }))) as u16);
        m.w_u32(pPrim /* POLY_G4::mTag */, 0x80000000u32);
        {
            let __a = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            let __v = 0x5030024cu32;
            m.w_u32(__a, __v);
        }
        {
            let __t20 = pPrim.wrapping_add(4 /* POLY_G4::mMode */);
            {
                let __a = __t20;
                let __v = (m.r_u32(__t20) | 0x22000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = pPrim.wrapping_add(0xf /* POLY_G4::mf */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x10 /* POLY_G4::mCol0 */);
            let __v = rgb;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x14 /* POLY_G4::mCol1 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x28 /* POLY_G4::mCol2 */);
            let __v = rgb;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x2c /* POLY_G4::mCol3 */);
            let __v = (rgb | 0x80000000u32);
            m.w_u32(__a, __v);
        }
        _sx33 = i.wrapping_mul(14i32);
        {
            let __a = pPrim.wrapping_add(0x18 /* POLY_G4::mXy0 */);
            let __v = ((((((prim_x0 as i32).wrapping_sub((prim_w0 as i32))).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | (((_sx33 as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x1c /* POLY_G4::mZ0 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x20 /* POLY_G4::mXy1 */);
            let __v = (((((prim_x0 as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | (((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x24 /* POLY_G4::mZ1 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x30 /* POLY_G4::mXy2 */);
            let __v = ((((((prim_x as i32).wrapping_sub((prim_w as i32))).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x34 /* POLY_G4::mZ2 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x38 /* POLY_G4::mXy3 */);
            let __v = (((((prim_x as i32).wrapping_add(0x700i32)).wrapping_shl(4u32) & 0xffffi32) | ((((i.wrapping_mul(14i32) as u16) as i32).wrapping_add(14i32)).wrapping_add(0xf20i32)).wrapping_shl(19u32)) as u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = pPrim.wrapping_add(0x3c /* POLY_G4::mZ3 */);
            let __v = z_prio;
            m.w_u32(__a, __v);
        }
        {
            let __t21: u32 = 0x4f0800u32;
            let __t22: u32 = pPrim;
            let __t23: u32 = ot_prio;
            {
            let _ = m.call(0x1378e0, &[rt::sx(__t21), rt::sx(__t22), rt::sx(__t23)], &[]);
        }
        };
        pPrim = pPrim.wrapping_add(0x40);
        i = i.wrapping_add(1i32);
    }
}

pub(super) fn run_21d520(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        fade_trans02_21d520_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as u32, rt_arg(int, 2) as u8, rt_arg(int, 3) as u32, rt_arg(int, 4) as u32);
        (0, Ps2F32::ZERO)
    }
}

