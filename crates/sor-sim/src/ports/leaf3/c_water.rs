//! `c_water`: water surfaces (`classWATER_SURFACE`) and their manager
//! (`classWATER`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classWATER_SURFACE::disp_off()` at 0x3045f0: hides the surface
/// (`mDisp_flg` at +0x27c = 0).
pub fn water_surface_disp_off(g: &mut dyn Guest, this: u32) {
    g.write_u32(this.wrapping_add(636), 0);
}

pub fn water_surface_disp_off_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    water_surface_disp_off(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classWATER_SURFACE::disp_on()` at 0x304600: shows the surface
/// (`mDisp_flg` at +0x27c = 1).
pub fn water_surface_disp_on(g: &mut dyn Guest, this: u32) {
    g.write_u32(this.wrapping_add(636), 1);
}

pub fn water_surface_disp_on_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    water_surface_disp_on(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classWATER::init()` at 0x307d90.
///
/// Clears the memory block, the release block and the surface list.
/// Returns 1.
pub fn water_init(g: &mut dyn Guest, this: u32) -> u32 {
    g.write_u32(this, 0);
    g.write_u32(this.wrapping_add(4), 0);
    g.write_u32(this.wrapping_add(8), 0);
    1
}

pub fn water_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = water_init(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// Current page of the double-buffered ripple height fields.
const RIPPLE_PAGE: u32 = 0x4e_a14a;
/// `1.0f`.
const ONE_BITS: u32 = 0x3f80_0000;

/// `(float)u` for an unsigned int as the compiler emits it: `cvt.s.w`
/// directly when the top bit is clear, otherwise halve (keeping the low
/// bit), convert and double.
fn u32_to_f(u: u32) -> Ps2F32 {
    if (u as i32) >= 0 {
        Ps2F32::from_i32(u as i32)
    } else {
        let h = Ps2F32::from_i32(((u >> 1) | (u & 1)) as i32);
        h + h
    }
}

/// `classWATER_SURFACE::add_impulse(float*, float)` at 0x304610.
///
/// Drops a ripple: when `pos` (x, y, z) lies inside the surface's XZ
/// bounds (+4..+0x10), adds `power` to the matching cell of the ripple
/// buffer that is not current (`mpBuf[page ^ 1]` at +0x244). The grid is
/// `mWidth` x `mHeight` (+0x234, +0x238) with row stride `mSize_x`
/// (+0x23c) and a 4-cell border.
pub fn water_surface_add_impulse(g: &mut dyn Guest, this: u32, pos: u32, power: Ps2F32) {
    let px = g.read_f32(pos);
    let x_min = g.read_f32(this.wrapping_add(4));
    let page = g.read_u8(RIPPLE_PAGE) as u32;
    if px.ps2_lt(x_min) {
        return;
    }
    let pz = g.read_f32(pos.wrapping_add(8));
    let z_min = g.read_f32(this.wrapping_add(8));
    if pz.ps2_lt(z_min) {
        return;
    }
    let x_max = g.read_f32(this.wrapping_add(12));
    if x_max.ps2_lt(px) {
        return;
    }
    let z_max = g.read_f32(this.wrapping_add(16));
    if z_max.ps2_lt(pz) {
        return;
    }
    let h = u32_to_f(g.read_u32(this.wrapping_add(568)).wrapping_sub(1));
    let width = g.read_u32(this.wrapping_add(564));
    let size_x = g.read_u32(this.wrapping_add(572));
    let row = (h * ((pz - z_min) / (z_max - z_min)))
        .to_i32()
        .wrapping_add(1);
    let z = row.wrapping_mul(size_x as i32);
    let w = u32_to_f(width.wrapping_sub(1));
    let buf = g.read_u32(this.wrapping_add(580).wrapping_add((page ^ 1) << 2));
    let x = (w * ((px - x_min) / (x_max - x_min))).to_i32();
    let cell = buf.wrapping_add((x.wrapping_add(4).wrapping_add(z) as u32) << 2);
    let v = g.read_f32(cell);
    g.write_f32(cell, v + power);
}

pub fn water_surface_add_impulse_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    water_surface_add_impulse(g, i[0] as u32, i[1] as u32, f[0]);
    (0, Ps2F32::ZERO)
}

/// `classWATER_SURFACE::param_set_default(unsigned int)` at 0x306670.
///
/// Resets render parameter set `path` (0x80 bytes at +0x30): unit scale
/// (z scale too for types 2, 5 and 6), alpha 68, colours 0xfffefeff and
/// 0x80606060, and a matrix whose only non-zero entries are [0][0],
/// [2][1] and [3][2] (all 1.0, as the original writes them).
pub fn water_surface_param_set_default(g: &mut dyn Guest, this: u32, path: u32) {
    let p = this.wrapping_add(path << 7).wrapping_add(48);
    let ty = g.read_u8(p);
    g.write_u32(p.wrapping_add(4), ONE_BITS);
    g.write_u32(p.wrapping_add(8), ONE_BITS);
    if matches!(ty, 2 | 5 | 6) {
        g.write_u32(p.wrapping_add(12), ONE_BITS);
    }
    g.write_u64(p.wrapping_add(16), 68);
    g.write_u32(p.wrapping_add(24), 0xfffe_feff);
    g.write_u32(p.wrapping_add(32), 0x8060_6060);
    for k in 0..16u32 {
        let v = if matches!(k, 0 | 9 | 14) { ONE_BITS } else { 0 };
        g.write_u32(p.wrapping_add(64 + 4 * k), v);
    }
}

pub fn water_surface_param_set_default_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    water_surface_param_set_default(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// `classWATER::get_water(classWATER_SURFACE*)` at 0x307c30.
///
/// Returns the water block owning `surface` (its header word 12 bytes
/// before it, plus 16), or the first block when `surface` is null; 0 when
/// there is none.
pub fn water_get_water(g: &mut dyn Guest, this: u32, surface: u32) -> u32 {
    let v = if surface == 0 {
        g.read_u32(this.wrapping_add(8))
    } else {
        g.read_u32(surface.wrapping_sub(12))
    };
    if v == 0 {
        0
    } else {
        v.wrapping_add(16)
    }
}

pub fn water_get_water_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = water_get_water(g, i[0] as u32, i[1] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classWATER::memory_release_check(WATER_MCB*)` at 0x307db0.
///
/// Unlinks every memory block of type 45 (released) from the list `p` and
/// pushes it onto the release list (+4). Returns the new list head.
pub fn water_memory_release_check(g: &mut dyn Guest, this: u32, p: u32) -> u32 {
    let mut head = p;
    let mut prev = 0u32;
    let mut cur = p;
    while cur != 0 {
        let ty = g.read_u8(cur);
        let next = g.read_u32(cur.wrapping_add(4));
        if ty == 45 {
            if prev != 0 {
                g.write_u32(prev.wrapping_add(4), next);
            } else {
                head = next;
            }
            let rel = g.read_u32(this.wrapping_add(4));
            g.write_u32(cur.wrapping_add(4), rel);
            g.write_u32(this.wrapping_add(4), cur);
        } else {
            prev = cur;
        }
        cur = next;
    }
    head
}

pub fn water_memory_release_check_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = water_memory_release_check(g, i[0] as u32, i[1] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
