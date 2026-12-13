//! `c_message` functions on the boot path, written by hand.
//!
//! `classMESSAGE::disp_char_sub` has no decomp source (it is not in the
//! function map's sources), so it is written here as value-level Rust that
//! follows the retail code at `0x215120` statement by statement.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// Packet allocator and the work it allocates from (`0x1e8f00(work, size)`).
const PRIM_ALLOC: u32 = 0x001e_8f00;
const PRIM_WORK: u32 = 0x004e_a140;
/// Hands one finished GIF packet to the draw list (`0x1378e0(list, prim, 4)`).
const PRIM_ENTRY: u32 = 0x0013_78e0;
const DRAW_LIST: u32 = 0x004f_0800;
/// Per-font-colour table, 32 bytes an entry: +0 colour/alpha word and +8 tex
/// flags of the character; +0x10 and +0x18 the same for its outline.
const COLOR_TBL: u32 = 0x0044_1400;
/// The eight outline offsets, `(dx, dy)` as `i16` pairs.
const OUTLINE_OFS: u32 = 0x0049_ef70;

/// GIF tag word 0 (`EOP`, one loop) and the A+D tags.
const GIFTAG_EOP: u32 = 0x8000_0000;
const GIFTAG_AD: u32 = 0x0410_0048;
const GIFTAG_AD1: u32 = 0x0410_0009;
const GIFTAG_SPRITE: u32 = 0x4438_0354;
/// Screen offset added to the 12.4 vertex coordinates.
const OFS_X: u32 = 0x7000;
const OFS_Y: u32 = 0x7900;

/// Vertex word: `x | y << 16`, both offset to the GS drawing area.
#[inline]
fn xy(x: u32, y: u32) -> u32 {
    (x.wrapping_add(OFS_X) & 0xffff) | (y.wrapping_add(OFS_Y) << 16)
}

/// Low 24 bits of a colour word.
#[inline]
fn rgb(w: u32) -> u32 {
    w & 0x00ff_ffff
}

/// `disp_char_sub__12classMESSAGEFPUiP15classTEX_HANDLEUiUcUsUsUsUsUsUsUi`
/// at `0x215120` (1880 bytes).
///
/// Builds the GS packets for one character: a texture-flush and alpha
/// setup, the character sprite, eight outline sprites when the colour has an
/// outline, and a scissor reset. Allocates the packet buffer when `prim` is
/// null. Returns the end of the written packets, or 0 when `tex` is null or
/// the allocation fails.
#[allow(clippy::too_many_arguments)]
pub fn disp_char_sub_215120(
    m: &mut Mem<'_>,
    prim: u32,
    tex: u32,
    flag: u32,
    alpha: u8,
    u0: u16,
    v0: u16,
    w0: u16,
    h0: u16,
    x0: u16,
    y0: u16,
    z0: u32,
) -> u32 {
    if tex == 0 {
        return 0;
    }
    let col = (flag >> 8) & 0xf;
    let ent = COLOR_TBL.wrapping_add(col << 5);
    let mut p = prim;
    if p == 0 {
        let mut size = 0x88u32;
        if flag & 0x2000 != 0 && (m.r_u32(ent.wrapping_add(0x10)) >> 24) & 0xff != 0 {
            size += 0x240;
        }
        p = m.call(PRIM_ALLOC, &[sx(PRIM_WORK), sx(size)], &[]).0 as u32;
    }
    if p == 0 {
        return 0;
    }

    let (u0, v0, w0, h0, x0, y0) =
        (u0 as u32, v0 as u32, w0 as u32, h0 as u32, x0 as u32, y0 as u32);
    // Texel rectangle in 12.4, half a texel in from each edge.
    let tu0 = ((u0 << 4) + 8) & 0xffff;
    let tu1 = ((((u0 + w0) & 0xffff) << 4).wrapping_sub(8)) & 0xffff;
    let tv0 = ((v0 << 4) + 8) & 0xffff;
    let tv1 = ((((v0 + h0) & 0xffff) << 4).wrapping_sub(8)) & 0xffff;
    // Scaled size (scale in eighths, from the flag's low two nibbles).
    let sw = ((w0.wrapping_mul(flag & 0xf)) >> 3) & 0xffff;
    let sh = ((h0.wrapping_mul((flag >> 4) & 0xf)) >> 3) & 0xffff;
    let sx0 = (x0 << 4) & 0xffff;
    let sx1 = ((x0 + sw) << 4) & 0xffff;
    let sy0 = (y0 << 3) & 0xffff;
    let sy1 = ((y0 + sh) << 3) & 0xffff;
    let slant = ((sh + 7) << 1) & 0xffff;
    // Corners: top-left x, top-right x, bottom-left x, bottom-right x, and
    // their ys. Bit 15 slants the top right and the bottom left (italics);
    // bit 14 grows the character up and down.
    let (mut xtl, mut xtr, mut xbl, mut xbr) = (sx0, sx1, sx0, sx1);
    if flag & 0x8000 != 0 {
        xtl = sx0.wrapping_add(slant) & 0xffff;
        xtr = sx1.wrapping_add(slant) & 0xffff;
        xbl = sx0.wrapping_sub(slant) & 0xffff;
        xbr = sx1.wrapping_sub(slant) & 0xffff;
    }
    let (mut ytop, mut ybot) = (sy0, sy1);
    if flag & 0x4000 != 0 {
        ytop = sy0.wrapping_sub(slant) & 0xffff;
        ybot = sy1.wrapping_add(slant) & 0xffff;
    }

    // TEXFLUSH and the alpha setup.
    m.w_u32(p, GIFTAG_EOP);
    m.w_u32(p.wrapping_add(4), GIFTAG_AD);
    m.w_u64(p.wrapping_add(8), 0x5_020b);
    m.call(PRIM_ENTRY, &[sx(DRAW_LIST), sx(p), 4], &[]);
    m.w_u32(p.wrapping_add(16), GIFTAG_EOP);
    m.w_u32(p.wrapping_add(20), GIFTAG_AD1);
    m.w_u64(p.wrapping_add(24), 5);
    m.call(PRIM_ENTRY, &[sx(DRAW_LIST), sx(p.wrapping_add(16)), 4], &[]);
    p = p.wrapping_add(32);

    let alpha = alpha as u32;
    let a24 = alpha << 24;
    let clut = (flag >> 20) & 3;
    let page = (flag >> 16) & 0xf;
    let uv_tl = tu0 | (tv0 << 16);
    let uv_tr = tu1 | (tv0 << 16);
    let uv_bl = tu0 | (tv1 << 16);
    let uv_br = tu1 | (tv1 << 16);

    // The character.
    let c0 = m.r_u32(ent);
    let a = alpha.wrapping_mul((c0 >> 24) & 0xff) >> 7;
    m.w_u32(p, GIFTAG_EOP);
    m.w_u32(p.wrapping_add(4), GIFTAG_SPRITE);
    m.w_u32(p.wrapping_add(16), tex);
    m.w_u16(p.wrapping_add(20), clut as u16);
    m.w_u16(p.wrapping_add(22), page as u16);
    let f = m.r_u32(ent.wrapping_add(8));
    let t = m.r_u32(p.wrapping_add(4)) | f;
    m.w_u32(p.wrapping_add(4), t);
    m.w_u8(p.wrapping_add(15), a as u8);
    let c0 = m.r_u32(ent);
    m.w_u32(p.wrapping_add(8), a24 | rgb(c0));
    m.w_u32(p.wrapping_add(24), uv_tl);
    m.w_u32(p.wrapping_add(28), uv_tr);
    m.w_u32(p.wrapping_add(48), uv_bl);
    m.w_u32(p.wrapping_add(52), uv_br);
    m.w_u32(p.wrapping_add(32), xy(xtl, ytop));
    m.w_u32(p.wrapping_add(36), z0);
    m.w_u32(p.wrapping_add(40), xy(xtr, ytop));
    m.w_u32(p.wrapping_add(44), z0);
    m.w_u32(p.wrapping_add(56), xy(xbl, ybot));
    m.w_u32(p.wrapping_add(60), z0);
    m.w_u32(p.wrapping_add(64), xy(xbr, ybot));
    m.w_u32(p.wrapping_add(68), z0);
    m.call(PRIM_ENTRY, &[sx(DRAW_LIST), sx(p), 4], &[]);
    p = p.wrapping_add(72);

    // The outline: the same sprite eight times, one z closer, moved by each
    // outline offset.
    if flag & 0x2000 != 0 && (m.r_u32(ent.wrapping_add(0x10)) >> 24) & 0xff != 0 {
        let c1 = m.r_u32(ent.wrapping_add(0x10));
        let a = alpha.wrapping_mul((c1 >> 24) & 0xff) >> 8;
        let z = z0.wrapping_sub(1);
        let mut ofs = OUTLINE_OFS;
        for _ in 0..8 {
            m.w_u32(p, GIFTAG_EOP);
            m.w_u32(p.wrapping_add(4), GIFTAG_SPRITE);
            m.w_u32(p.wrapping_add(16), tex);
            m.w_u16(p.wrapping_add(20), clut as u16);
            m.w_u16(p.wrapping_add(22), page as u16);
            let f = m.r_u32(ent.wrapping_add(0x18));
            let t = m.r_u32(p.wrapping_add(4)) | f;
            m.w_u32(p.wrapping_add(4), t);
            m.w_u8(p.wrapping_add(15), a as u8);
            let c1 = m.r_u32(ent.wrapping_add(0x10));
            m.w_u32(p.wrapping_add(8), a24 | rgb(c1));
            m.w_u32(p.wrapping_add(24), uv_tl);
            m.w_u32(p.wrapping_add(28), uv_tr);
            m.w_u32(p.wrapping_add(48), uv_bl);
            m.w_u32(p.wrapping_add(52), uv_br);
            for (k, (cx, cy)) in [(xtl, ytop), (xtr, ytop), (xbl, ybot), (xbr, ybot)]
                .into_iter()
                .enumerate()
            {
                let dx = m.r_i16(ofs) as i32 as u32;
                let dy = m.r_i16(ofs.wrapping_add(2)) as i32 as u32;
                let o = 32 + if k < 2 { k as u32 * 8 } else { 8 + k as u32 * 8 };
                m.w_u32(p.wrapping_add(o), xy(cx.wrapping_add(dx), cy.wrapping_add(dy)));
                m.w_u32(p.wrapping_add(o + 4), z);
            }
            m.call(PRIM_ENTRY, &[sx(DRAW_LIST), sx(p), 4], &[]);
            p = p.wrapping_add(72);
            ofs = ofs.wrapping_add(4);
        }
    }

    // Texture flush, then the scissor back to the character's texel box.
    m.w_u32(p, GIFTAG_EOP);
    m.w_u32(p.wrapping_add(4), GIFTAG_AD);
    m.w_u64(p.wrapping_add(8), 0x5_008d);
    m.call(PRIM_ENTRY, &[sx(DRAW_LIST), sx(p), 4], &[]);
    let scissor = ((tu0 as u64 >> 4) << 4)
        | 0xa
        | ((tu1 as u64 >> 4) << 14)
        | ((tv0 as u64 >> 4) << 24)
        | ((tv1 as u64 >> 4) << 34);
    m.w_u32(p.wrapping_add(16), GIFTAG_EOP);
    m.w_u32(p.wrapping_add(20), GIFTAG_AD1);
    m.w_u64(p.wrapping_add(24), scissor);
    m.call(PRIM_ENTRY, &[sx(DRAW_LIST), sx(p.wrapping_add(16)), 4], &[]);
    p.wrapping_add(32)
}

pub(super) fn run_215120(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let r = disp_char_sub_215120(
        m,
        arg(int, 1) as u32,
        arg(int, 2) as u32,
        arg(int, 3) as u32,
        arg(int, 4) as u8,
        arg(int, 5) as u16,
        arg(int, 6) as u16,
        arg(int, 7) as u16,
        arg(int, 8) as u16,
        arg(int, 9) as u16,
        arg(int, 10) as u16,
        arg(int, 11) as u32,
    );
    (sx(r), Ps2F32::ZERO)
}
