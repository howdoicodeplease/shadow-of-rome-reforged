//! `c_model.cpp`: `classMODEL` part display helpers.

use sor_ps2::Ps2F32;

use super::abi::{a, void};
use crate::gen::GenPort;
use crate::guest::Guest;

/// `classMODEL::parts_disp_change_set` (0x14dac0): shows or hides every
/// part by comparing its table flags (`MOD_PARTS_TBL.mFlag`, +0x40) with
/// the model's part display attributes (`mParts_disp_attr`, +0x128).
///
/// The original re-reads `mParts_disp_attr`, `mParts_num` and `mFlag`
/// where it uses them (the part work it stores to may alias them), so the
/// port does too.
pub fn parts_disp_change_set(g: &mut dyn Guest, this: u32) {
    let attr_at = this.wrapping_add(0x128);
    let head = g.read_u32(this.wrapping_add(0x78));
    let mut pw = g.read_u32(this.wrapping_add(0x7c));
    let mut pt = head.wrapping_add(0x10);
    if (g.read_u16(this.wrapping_add(0x68)) as i32) <= 0 {
        return;
    }
    let mut i: i32 = 0;
    loop {
        let flag = g.read_u32(pt.wrapping_add(0x40));
        let hide = hidden(g, attr_at, flag);
        let kind = g.read_u8(this.wrapping_add(0x132)) as u32;
        let show = !hide && g.read_u32(pt.wrapping_add(0x3c)) & (1u32 << (kind & 31)) != 0;
        let at = pw.wrapping_add(4);
        if show {
            if flag & 1 != 0 {
                let v = g.read_u32(at);
                g.write_u32(at, v | 0x0100_0000);
            }
            if g.read_u32(pt.wrapping_add(0x40)) & 2 != 0 {
                let v = g.read_u32(at);
                g.write_u32(at, v | 0x0200_0000);
            }
        } else {
            let v = g.read_u32(at);
            g.write_u32(at, v & 0xfcff_ffff);
        }
        i += 1;
        pt = pt.wrapping_add(0x50);
        pw = pw.wrapping_add(0x180);
        if i >= g.read_u16(this.wrapping_add(0x68)) as i32 {
            break;
        }
    }
}

/// GS `TEX0` of the stencil frame (`DAT_004ec4a8`); only TBP0 is read.
const STENCIL_TEX0: u32 = 0x004e_c4a8;

/// `classMODEL::draw_entry_stencil_after` (0x151740): builds the DMA/GIF
/// packet that copies the stencil buffer back over the frame, eight
/// 64-pixel strips of sprites, faded by `mFade_alpha` (+0x130).
pub fn draw_entry_stencil_after(g: &mut dyn Guest, this: u32, f: u32) {
    let sd = |g: &mut dyn Guest, off: u32, v: u64| g.write_u64(f.wrapping_add(off), v);
    sd(g, 0x00, 0x1000_0035);
    g.write_u32(f.wrapping_add(0x08), 0);
    g.write_u32(f.wrapping_add(0x0c), 0x5000_0035);
    sd(g, 0x10, 0x1000_0000_0000_8034);
    sd(g, 0x18, 0xe);
    // FRAME.FBP = TBP0 * 64 / 2048 (signed int division; TBP0 is 14 bits).
    let tbp = (g.read_u16(STENCIL_TEX0) & 0x3fff) as i32;
    let fbp = (tbp << 6) / 2048;
    sd(g, 0x20, (fbp as i64 as u64) | 0x8_0000);
    sd(g, 0x28, 0x4c);
    sd(g, 0x30, 0x5_000d);
    sd(g, 0x38, 0x47);
    sd(g, 0x40, 0x1_3100_00b0);
    sd(g, 0x48, 0x4e);
    sd(g, 0x50, 0x156);
    sd(g, 0x58, 0);
    sd(g, 0x60, 0x6_2402_0f00);
    sd(g, 0x68, 6);
    sd(g, 0x70, 0);
    sd(g, 0x78, 0x14);
    sd(g, 0x80, 0);
    sd(g, 0x88, 0x3f);
    let alpha = g.read_u8(this.wrapping_add(0x130)) as u64;
    sd(g, 0x90, 0x64 | alpha << 32);
    sd(g, 0x98, 0x42);
    sd(g, 0xa0, 0x80_8080_8080);
    sd(g, 0xa8, 1);
    let mut pd = 0xb0u32;
    for x in (0u64..512).step_by(64) {
        for (lo, hi) in [
            (x | (x + 63) << 16 | 0xdf << 48, 0x40),
            (0x8_0008, 3),
            (0x80ff_fff7_7900_7000, 4),
            (0xe08_2008, 3),
            (0x80ff_fff7_8700_9000, 4),
        ] {
            sd(g, pd, lo);
            sd(g, pd + 8, hi);
            pd += 0x10;
        }
    }
    sd(g, pd, 0x00df_0000_01ff_0000);
    sd(g, pd + 8, 0x40);
    sd(g, 0x340, 0x5_020b);
    sd(g, 0x348, 0x47);
    sd(g, 0x350, 0x3100_00b0);
    sd(g, 0x358, 0x4e);
    sd(g, 0x360, 0x7000_0000);
    g.write_u32(f.wrapping_add(0x368), 0);
    g.write_u32(f.wrapping_add(0x36c), 0);
}

/// The `flg` decision of [`parts_disp_change_set`]: true hides the part.
fn hidden(g: &mut dyn Guest, attr_at: u32, flag: u32) -> bool {
    if flag & 0x54 != 0 {
        let attr = g.read_u32(attr_at) & 0xf;
        let need = match attr {
            0 => Some(0x10),
            1 => Some(0x4),
            2 => Some(0x40),
            _ => None,
        };
        if need.is_some_and(|n| flag & n == 0) {
            return true;
        }
    }
    if flag & 0xa8 != 0 {
        let attr = g.read_u32(attr_at) & 0xf0;
        let need = match attr {
            0 => Some(0x20),
            0x10 => Some(0x8),
            0x20 => Some(0x80),
            _ => None,
        };
        if need.is_some_and(|n| flag & n == 0) {
            return true;
        }
    }
    let side = flag & 0x300;
    if side == 0x100 && g.read_u32(attr_at) & 0x100 != 0 {
        return true;
    }
    if side == 0x200 && g.read_u32(attr_at) & 0x100 == 0 {
        return true;
    }
    for (f, m) in [
        (0x400, 0x200),
        (0x800, 0x400),
        (0x1_0000, 0x1_0000),
        (0x2_0000, 0x2_0000),
        (0x4_0000, 0x4_0000),
        (0x8_0000, 0x8_0000),
        (0x10_0000, 0x10_0000),
    ] {
        if flag & f != 0 && g.read_u32(attr_at) & m != 0 {
            return true;
        }
    }
    let set = g.read_u32(attr_at) & 0x20_0000 != 0;
    if flag & 0x20_0000 != 0 {
        !set
    } else {
        set
    }
}

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x151740,
        name: "draw_entry_stencil_after__10classMODELFP25MD_STENCIL_TO_FRAME_TRANS",
        run: |g, i, _: &[Ps2F32]| {
            draw_entry_stencil_after(g, a(i, 0), a(i, 1));
            void()
        },
    },
    GenPort {
        addr: 0x14dac0,
        name: "parts_disp_change_set__10classMODELFv",
        run: |g, i, _: &[Ps2F32]| {
            parts_disp_change_set(g, a(i, 0));
            void()
        },
    },
];
