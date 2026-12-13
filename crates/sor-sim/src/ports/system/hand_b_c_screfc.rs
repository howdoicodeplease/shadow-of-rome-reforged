//! Ports of `c_screfc` (screen effects) functions the translator could not
//! draft.

use crate::guest::Guest;
use crate::rt::{self, sx, Mem};
use sor_ps2::Ps2F32;

/// `memcpy`.
const MEMCPY: u32 = 0x125ba0;
/// `memset`.
const MEMSET: u32 = 0x125d58;
/// `printf`.
const PRINTF: u32 = 0x126f60;
/// `classSCREFC::init_work(SCREFC_HDR *, unsigned char)`.
const INIT_WORK: u32 = 0x2e3240;

/// The scratchpad, where old-format data is unpacked.
const SCRATCHPAD: u32 = 0x7000_0000;

// classSCREFC.
/// `mWork[16]`, 0x200 bytes each, at the start of the object.
const WORK_COUNT: u32 = 16;
const WORK_SIZE: u32 = 0x200;
/// Free texture stacks and their counts.
const SCREFC_FREE_A: u32 = 0x7400;
const SCREFC_FREE_B: u32 = 0x7600;
const SCREFC_FREE_A_NUM: u32 = 0x7800;
const SCREFC_FREE_B_NUM: u32 = 0x7804;
/// `mModule[5]`.
const SCREFC_MODULE: u32 = 0x7808;
const SCREFC_MODULE_COUNT: u32 = 5;
const SCREFC_FLAG_7844: u32 = 0x7844;
const SCREFC_FLAG_7845: u32 = 0x7845;
const SCREFC_FLAG_7846: u32 = 0x7846;

// SCREFC_HDR, the first 0x10 bytes of every work.
const HDR_ID: u32 = 0x0;
const HDR_DISPLV: u32 = 0x1;
const HDR_PRI: u32 = 0x2;
const HDR_ACTIVE: u32 = 0x3;
const HDR_ATTR: u32 = 0x4;
const HDR_DATA_SIZE: u32 = 0x6;
const HDR_HASHCODE: u32 = 0x8;
const HDR_MODULE: u32 = 0xc;
const HDR_SIZE: u32 = 0x10;

/// `"SCREFCBASE SIZE = %d\n"`.
const STR_BASE_SIZE: u32 = 0x4a0830;

/// The number of data words of an effect whose `___DATA_END___` is at
/// `end`: the words between the header and it.
const fn data_words(end: u32) -> u16 {
    ((end - HDR_SIZE) / 4) as u16
}

/// Gives a module's two textures back to the free stacks.
fn free_module(m: &mut Mem<'_>, this: u32, module: u32) {
    for (field, stack, count) in [
        (0, SCREFC_FREE_A, SCREFC_FREE_A_NUM),
        (4, SCREFC_FREE_B, SCREFC_FREE_B_NUM),
    ] {
        let tex = m.r_u32(module.wrapping_add(field));
        if tex != 0 {
            let n = m.r_u32(this.wrapping_add(count));
            m.w_u32(this.wrapping_add(count), n.wrapping_add(1));
            m.w_u32(this.wrapping_add(n << 2).wrapping_add(stack), tex);
        }
    }
    m.w_u32(module, 0);
    m.w_u32(module.wrapping_add(4), 0);
}

/// `classSCREFC::calc_2n(int)`: log2 of the power of two that holds `n`.
const CALC_2N: u32 = 0x2b97e0;
/// `classSCREFC::reduction(dst, src, dw, dh, sw, sh, filter, work, mask)`.
const REDUCTION: u32 = 0x2d76b0;
/// `classSCREFC::make_clut(clut, alpha, alpha_t, alpha_num)`.
const MAKE_CLUT_ALPHA: u32 = 0x2b9390;
/// `classSCREFC::make_clut(clut, object_id)`.
const MAKE_CLUT_ID: u32 = 0x2b9470;
/// `classSCREFC::trans_clut(adr, clut)`.
const TRANS_CLUT: u32 = 0x2b9920;
/// `classSCREFC::rgb_to_alpha(dst, src, w, h, mode)`.
const RGB_TO_ALPHA: u32 = 0x2bd0e0;

// classSCREFC: the GIF packet being built.
/// The register list of the open primitive (0 when none is open).
const PKT_REGS: u32 = 0x7820;
/// Its register count.
const PKT_NREG: u32 = 0x7828;
/// Its GIF data format.
const PKT_FLG: u32 = 0x782c;
/// Where its GIF tag goes.
const PKT_TAG: u32 = 0x7830;
/// The write position.
const PKT_CUR: u32 = 0x783c;
/// The module being recorded, or null.
const SCREFC_CUR_MODULE: u32 = 0x7840;
const SCREFC_SCISSOR_T: u32 = 0x78c0;
const SCREFC_SCISSOR_B: u32 = 0x78c4;
const SCREFC_SCISSOR_R: u32 = 0x78c8;
/// The frame page the CLUT is uploaded to.
const SCREFC_CLUT_ADR: u32 = 0x78d0;

// SCREFC_MODULE.
const MODULE_PKT_BASE: u32 = 0x8;
const MODULE_MARK_NUM: u32 = 0xe;
const MODULE_MARK: u32 = 0x10;

// SCREFC_AFTER_IMAGE.
const AI_ALPHA: u32 = 0x10;
const AI_ALPHA_T: u32 = 0x20;
const AI_ALPHA_NUM: u32 = 0x30;
const AI_OBJECT_ID: u32 = 0x34;
const AI_P_RATE: u32 = 0x44;
const AI_C_RATE: u32 = 0x48;
const AI_POWER: u32 = 0x4d;
const AI_COUNT: u32 = 0x54;

// GS registers, as A+D addresses.
const GS_PRIM: u64 = 0x00;
const GS_RGBAQ: u64 = 0x01;
const GS_UV: u64 = 0x03;
const GS_XYZ2: u64 = 0x05;
const GS_TEX0_2: u64 = 0x07;
const GS_CLAMP_2: u64 = 0x09;
const GS_XYZ3: u64 = 0x0d;
const GS_TEX1_2: u64 = 0x15;
const GS_TEXA: u64 = 0x3b;
const GS_TEXFLUSH: u64 = 0x3f;
const GS_SCISSOR_2: u64 = 0x41;
const GS_ALPHA_2: u64 = 0x43;
const GS_TEST_2: u64 = 0x48;
const GS_FRAME_2: u64 = 0x4d;
const GS_ZBUF_2: u64 = 0x4f;

/// TEX0: CLUT loaded (CLD 1).
const TEX0_CLD: u64 = 1 << 61;

/// The four A+D words of one sprite: its two corners.
type Sprite = [(u64, u64); 4];

/// Full-height strip of the frame, lit.
const SPRITE_FRAME: Sprite = [
    (0x0008_0008, GS_UV),
    (0xffff_ffff_7900_7080, GS_XYZ3),
    (0x1c09_1009, GS_UV),
    (0xffff_ffff_9500_8080, GS_XYZ2),
];
/// Half-height strip from the reduced image.
const SPRITE_REDUCED: Sprite = [
    (0x0008_0008, GS_UV),
    (0xffff_ffff_7900_7000, GS_XYZ3),
    (0x0709_1009, GS_UV),
    (0xffff_ffff_8000_8000, GS_XYZ2),
];
/// Half-height strip from the full frame.
const SPRITE_SHRINK: Sprite = [
    (0x0008_0008, GS_UV),
    (0xffff_ffff_7900_7000, GS_XYZ3),
    (0x0e09_2009, GS_UV),
    (0xffff_ffff_8000_8000, GS_XYZ2),
];
/// Half-height strip, texel centres, into a work buffer.
const SPRITE_ACCUMULATE: Sprite = [
    (0x0008_0008, GS_UV),
    (0x7900_7000, GS_XYZ3),
    (0x0708_1008, GS_UV),
    (0x8000_8000, GS_XYZ2),
];
const SPRITE_COPY: Sprite = [
    (0x0008_0008, GS_UV),
    (0x7900_7000, GS_XYZ3),
    (0x0709_1009, GS_UV),
    (0x8000_8000, GS_XYZ2),
];
/// Full-screen strip from the reduced image.
const SPRITE_SCREEN: Sprite = [
    (0x0010_0010, GS_UV),
    (0xffff_ffff_7900_7000, GS_XYZ3),
    (0x0710_1010, GS_UV),
    (0xffff_ffff_8700_9000, GS_XYZ2),
];

/// Appends one A+D word pair to the packet.
fn pkt_ad(m: &mut Mem<'_>, this: u32, data: u64, reg: u64) {
    let cur = m.r_u32(this.wrapping_add(PKT_CUR));
    m.w_u64(cur, data);
    let cur = m.r_u32(this.wrapping_add(PKT_CUR));
    m.w_u64(cur.wrapping_add(8), reg);
    let cur = m.r_u32(this.wrapping_add(PKT_CUR));
    m.w_u32(this.wrapping_add(PKT_CUR), cur.wrapping_add(0x10));
}

/// `(end - start) / 16` as the original divides: signed, towards zero.
fn qwords_between(start: u32, end: u32) -> i32 {
    rt::div_s32(end.wrapping_sub(start) as i32, 16)
}

/// Opens an A+D primitive (PACKED, one register, 0xe) unless one is open
/// already; a different open primitive gets its GIF tag first.
fn pkt_open_ad(m: &mut Mem<'_>, this: u32) {
    const FLG: u32 = 0;
    const NREG: u32 = 1;
    const REGS: u64 = 0xe;
    let flg = m.r_u32(this.wrapping_add(PKT_FLG));
    if flg == FLG
        && m.r_u32(this.wrapping_add(PKT_NREG)) == NREG
        && m.r_u64(this.wrapping_add(PKT_REGS)) == REGS
    {
        return;
    }
    if m.r_u64(this.wrapping_add(PKT_REGS)) != 0 {
        let tag = m.r_u32(this.wrapping_add(PKT_TAG));
        let cur = m.r_u32(this.wrapping_add(PKT_CUR));
        let mut qwc = (qwords_between(tag, cur) as u32).wrapping_sub(1);
        if flg == 1 {
            qwc <<= 1;
        }
        let nreg = m.r_u32(this.wrapping_add(PKT_NREG));
        let mut nloop = if nreg == 0 { qwc >> 4 } else { qwc / nreg };
        if flg == 2 {
            nloop = qwc;
        }
        m.w_u64(
            tag,
            u64::from(flg) << 58 | u64::from(nloop) | u64::from(nreg) << 60,
        );
        let regs = m.r_u64(this.wrapping_add(PKT_REGS));
        let tag = m.r_u32(this.wrapping_add(PKT_TAG));
        m.w_u64(tag.wrapping_add(8), regs);
        m.w_u32(this.wrapping_add(PKT_FLG), 0);
        m.w_u32(this.wrapping_add(PKT_NREG), 0);
        m.w_u64(this.wrapping_add(PKT_REGS), 0);
    }
    let cur = m.r_u32(this.wrapping_add(PKT_CUR));
    m.w_u32(this.wrapping_add(PKT_CUR), cur.wrapping_add(0x10));
    m.w_u32(this.wrapping_add(PKT_TAG), cur);
    m.w_u32(this.wrapping_add(PKT_FLG), FLG);
    m.w_u32(this.wrapping_add(PKT_NREG), NREG);
    m.w_u64(this.wrapping_add(PKT_REGS), REGS);
}

/// Records the packet position in the module being recorded, if any.
fn pkt_mark(m: &mut Mem<'_>, this: u32) {
    let module = m.r_u32(this.wrapping_add(SCREFC_CUR_MODULE));
    if module == 0 {
        return;
    }
    let cur = m.r_u32(this.wrapping_add(PKT_CUR));
    let base = m.r_u32(module.wrapping_add(MODULE_PKT_BASE));
    let pos = qwords_between(base, cur);
    let n = m.r_u16(module.wrapping_add(MODULE_MARK_NUM));
    m.w_u16(module.wrapping_add(MODULE_MARK_NUM), n.wrapping_add(1));
    m.w_u16(
        module
            .wrapping_add(u32::from(n) << 1)
            .wrapping_add(MODULE_MARK),
        pos as u16,
    );
}

fn calc_2n(m: &mut Mem<'_>, this: u32, n: u32) -> u32 {
    m.call(CALC_2N, &[sx(this), u64::from(n)], &[]).0 as u32
}

/// The power of two that holds `n`.
fn pow2_size(m: &mut Mem<'_>, this: u32, n: u32) -> u32 {
    1u32.wrapping_shl(calc_2n(m, this, n))
}

/// Which of TEX0's two size fields the original works out first.
#[derive(Clone, Copy, PartialEq)]
enum First {
    Width,
    Height,
}

/// A TEX0 word for a `w` x `h` texture using the CLUT: `base` holds TBP0,
/// TBW and PSM, `high` the bits from TCC up.
fn tex0(m: &mut Mem<'_>, this: u32, w: u32, h: u32, first: First, base: u64, high: u64) -> u64 {
    let (tw, th) = if first == First::Width {
        let tw = calc_2n(m, this, w);
        (tw, calc_2n(m, this, h))
    } else {
        let th = calc_2n(m, this, h);
        (calc_2n(m, this, w), th)
    };
    let clut = m.r_u32(this.wrapping_add(SCREFC_CLUT_ADR));
    u64::from(clut) << 37 | u64::from(tw) << 26 | base | u64::from(th) << 30 | high | TEX0_CLD
}

/// SCISSOR for the columns `x0..=x1`, with the rows in `rows`.
fn scissor_x(x0: u32, x1: u32, rows: u64) -> u64 {
    u64::from(x0) | u64::from(x1) << 16 | rows
}

/// Draws `sprite` in `count` vertical strips `width` pixels wide (the GS
/// would run out of texture cache on one wide sprite).
fn strips(m: &mut Mem<'_>, this: u32, count: u32, width: u32, rows: u64, sprite: &Sprite) {
    for j in 0..count {
        let x = j * width;
        pkt_ad(m, this, scissor_x(x, x + width - 1, rows), GS_SCISSOR_2);
        for &(data, reg) in sprite {
            pkt_ad(m, this, data, reg);
        }
    }
}

/// Like [`strips`] for [`SPRITE_ACCUMULATE`] in 8 strips, marking the
/// packet before each corner.
fn marked_strips(m: &mut Mem<'_>, this: u32) {
    for j in 0..8 {
        let x = j * 32;
        pkt_ad(m, this, scissor_x(x, x + 31, ROWS_112), GS_SCISSOR_2);
        for corner in SPRITE_ACCUMULATE.chunks_exact(2) {
            pkt_mark(m, this);
            for &(data, reg) in corner {
                pkt_ad(m, this, data, reg);
            }
        }
    }
}

/// SCISSOR rows 0..=255 and 0..=111.
const ROWS_256: u64 = 0xff << 48;
const ROWS_112: u64 = 0x6f << 48;

/// TEX0 TCC and TFX bits.
const TEX0_RGBA_DECAL: u64 = 0xc << 32;
const TEX0_RGBA_MODULATE: u64 = 0x4 << 32;

/// Copies the frame down into the 256x224 work page behind it.
fn save_frame(m: &mut Mem<'_>, this: u32) {
    pkt_ad(m, this, 0, GS_TEX1_2);
    pkt_ad(m, this, 0xff << 32, GS_TEXA);
    let t = tex0(
        m,
        this,
        0x100,
        0xe0,
        First::Width,
        0x21_0f00,
        TEX0_RGBA_DECAL,
    );
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0x0204_0088, GS_FRAME_2);
    pkt_ad(m, this, 0x6fc_003f_c005, GS_CLAMP_2);
    pkt_ad(m, this, 0x316, GS_PRIM);
    strips(m, this, 8, 32, ROWS_256, &SPRITE_FRAME);
    pkt_ad(m, this, 0, GS_TEXFLUSH);
}

/// `screfc_after_image__11classSCREFCFP18SCREFC_AFTER_IMAGE` at `0x2d8b40` (8716 bytes), decomp `c_screfc/2d8b40_screfc_after_image.cpp`.
///
/// The after-image (motion trail) screen effect: reduces the frame, masks
/// it through the alpha and object-id CLUTs, accumulates the three p_rate
/// channels into work buffers behind the reduced image, converts them with
/// `rgb_to_alpha` and blends the result back over the screen.
pub fn screfc_after_image_2d8b40(g: &mut dyn Guest, p0: u32, p1: u32) {
    let m = &mut Mem::with_args(g, &[sx(p0), sx(p1)], &[]);
    screfc_after_image(m, p0, p1);
}

pub(super) fn run_2d8b40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let this = int.first().copied().unwrap_or(0) as u32;
    let work = int.get(1).copied().unwrap_or(0) as u32;
    screfc_after_image(m, this, work);
    (0, Ps2F32::ZERO)
}

fn screfc_after_image(m: &mut Mem<'_>, this: u32, wk: u32) {
    const CLUT_BYTES: u32 = 0x400;
    // unsigned int clut[256]
    let clut = m.enter(CLUT_BYTES);
    let trans_clut = |m: &mut Mem<'_>| {
        let adr = m.r_u32(this.wrapping_add(SCREFC_CLUT_ADR));
        super::lcall(
            m,
            clut,
            CLUT_BYTES,
            TRANS_CLUT,
            &[sx(this), sx(adr), sx(clut)],
            &[],
        );
    };

    pkt_open_ad(m, this);
    // Pages of one work buffer.
    let w = pow2_size(m, this, 0x100);
    let h = pow2_size(m, this, 0x70);
    let ofs = rt::div_s32((w as i32).wrapping_mul(h as i32), 2048) as u32;
    m.call(
        REDUCTION,
        &[sx(this), 0x78, 0, 0x100, 0x70, 0x200, 0xe0, 3, 0x98, 0],
        &[],
    );
    save_frame(m, this);

    // The reduced image through the alpha CLUT.
    let alpha_num = m.r_u32(wk.wrapping_add(AI_ALPHA_NUM));
    super::lcall(
        m,
        clut,
        CLUT_BYTES,
        MAKE_CLUT_ALPHA,
        &[
            sx(this),
            sx(clut),
            sx(wk.wrapping_add(AI_ALPHA)),
            sx(wk.wrapping_add(AI_ALPHA_T)),
            sx(alpha_num),
        ],
        &[],
    );
    trans_clut(m);
    let t = tex0(
        m,
        this,
        0x100,
        0x70,
        First::Width,
        0x1b1_1100,
        TEX0_RGBA_DECAL,
    );
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0x0004_0078, GS_FRAME_2);
    pkt_ad(m, this, 0x1bc_003f_c00a, GS_CLAMP_2);
    pkt_ad(m, this, 0x80_0000_0089, GS_ALPHA_2);
    pkt_ad(m, this, 0x356, GS_PRIM);
    strips(m, this, 4, 64, ROWS_112, &SPRITE_REDUCED);
    pkt_ad(m, this, 0, GS_TEXFLUSH);

    // The frame's object ids through the object-id CLUT.
    super::lcall(
        m,
        clut,
        CLUT_BYTES,
        MAKE_CLUT_ID,
        &[sx(this), sx(clut), sx(wk.wrapping_add(AI_OBJECT_ID))],
        &[],
    );
    trans_clut(m);
    let t = tex0(
        m,
        this,
        0x200,
        0xe0,
        First::Height,
        0x1b2_0000,
        TEX0_RGBA_DECAL,
    );
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0x0004_0078, GS_FRAME_2);
    let bottom = m.r_u32(this.wrapping_add(SCREFC_SCISSOR_B));
    let top = m.r_u32(this.wrapping_add(SCREFC_SCISSOR_T));
    pkt_ad(
        m,
        this,
        u64::from(top) << 24 | 0x7f_c00a | u64::from(bottom.wrapping_sub(1)) << 34,
        GS_CLAMP_2,
    );
    pkt_ad(m, this, 0x80_0000_0089, GS_ALPHA_2);
    pkt_ad(m, this, 0x356, GS_PRIM);
    pkt_ad(m, this, 0, GS_TEX1_2);
    strips(m, this, 4, 64, ROWS_112, &SPRITE_SHRINK);
    pkt_ad(m, this, 0, GS_TEXFLUSH);

    // The reduced image again, scaled by c_rate.
    let t = tex0(
        m,
        this,
        0x100,
        0x70,
        First::Width,
        0x1_0f00,
        TEX0_RGBA_MODULATE,
    );
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0x0004_0078, GS_FRAME_2);
    pkt_ad(m, this, 0x1bc_003f_c00a, GS_CLAMP_2);
    pkt_ad(m, this, 0x316, GS_PRIM);
    let c_rate = m.r_u32(wk.wrapping_add(AI_C_RATE));
    pkt_ad(
        m,
        this,
        u64::from(c_rate & 0xff_ffff) | 0x80_8000_0000,
        GS_RGBAQ,
    );
    strips(m, this, 4, 64, ROWS_112, &SPRITE_REDUCED);
    pkt_ad(m, this, 0, GS_TEXFLUSH);

    // A grey ramp as the CLUT.
    for i in 0..256u32 {
        m.w_u32(clut + 4 * i, i * 0x0101_0101);
    }
    trans_clut(m);

    // Accumulate the green, red and blue channels at their p_rate into the
    // three work buffers.
    pkt_ad(m, this, 0x1_3100_0000, GS_ZBUF_2);
    pkt_mark(m, this);
    pkt_ad(m, this, 0x3_0000, GS_TEST_2);
    pkt_ad(m, this, 0xffff_00ff_0004_0078, GS_FRAME_2);
    let t = tex0(
        m,
        this,
        0x100,
        0x70,
        First::Height,
        0x1b1_0700,
        TEX0_RGBA_DECAL,
    );
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0, GS_TEX1_2);
    pkt_mark(m, this);
    pkt_ad(m, this, 0x356, GS_PRIM);
    pkt_ad(m, this, 0, GS_CLAMP_2);
    let p_rate = m.r_u32(wk.wrapping_add(AI_P_RATE));
    pkt_ad(
        m,
        this,
        u64::from((p_rate >> 8) & 0xff) << 32 | 0x68,
        GS_ALPHA_2,
    );
    marked_strips(m, this);

    pkt_ad(m, this, 0xffff_ff00_0004_0078, GS_FRAME_2);
    let page = u64::from(ofs.wrapping_add(0x38) << 5) | 0x1b1_0000;
    let t = tex0(m, this, 0x100, 0x70, First::Width, page, TEX0_RGBA_DECAL);
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0, GS_CLAMP_2);
    let p_rate = m.r_u8(wk.wrapping_add(AI_P_RATE));
    pkt_ad(m, this, u64::from(p_rate) << 32 | 0x68, GS_ALPHA_2);
    marked_strips(m, this);

    pkt_ad(m, this, 0xff00_ffff_0004_0078, GS_FRAME_2);
    let page2 = (ofs << 1).wrapping_add(0x38);
    let page = u64::from(page2 << 5) | 0x1b1_0000;
    let t = tex0(m, this, 0x100, 0x70, First::Width, page, TEX0_RGBA_DECAL);
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0, GS_CLAMP_2);
    let p_rate = m.r_u32(wk.wrapping_add(AI_P_RATE));
    pkt_ad(
        m,
        this,
        u64::from((p_rate >> 16) & 0xff) << 32 | 0x68,
        GS_ALPHA_2,
    );
    marked_strips(m, this);

    // Save the frame again, then the first work buffer over the reduced
    // image.
    pkt_open_ad(m, this);
    pkt_ad(m, this, 0x1_3100_0000, GS_ZBUF_2);
    pkt_ad(m, this, 0x3_0000, GS_TEST_2);
    save_frame(m, this);
    pkt_ad(m, this, 0x00ff_ffff_0004_0038, GS_FRAME_2);
    let t = tex0(
        m,
        this,
        0x100,
        0x70,
        First::Width,
        0x1_1100,
        TEX0_RGBA_DECAL,
    );
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0, GS_TEX1_2);
    pkt_ad(m, this, 0x316, GS_PRIM);
    pkt_ad(m, this, 0, GS_CLAMP_2);
    strips(m, this, 4, 64, ROWS_112, &SPRITE_COPY);

    // The other two work buffers into its alpha.
    for (page, mode) in [(ofs.wrapping_add(0x38), 0), (page2, 2)] {
        let w = pow2_size(m, this, 0x100);
        let h = pow2_size(m, this, 0x70);
        m.call(
            RGB_TO_ALPHA,
            &[sx(this), sx(page), 0x78, sx(w), sx(h), mode],
            &[],
        );
        pkt_open_ad(m, this);
        pkt_ad(m, this, 0, GS_TEXFLUSH);
    }

    // Blend the result over the screen with `power`.
    pkt_ad(m, this, 0x60, GS_TEX1_2);
    pkt_ad(m, this, 0x80 << 32, GS_TEXA);
    let t = tex0(
        m,
        this,
        0x100,
        0x70,
        First::Width,
        0x1_0f00,
        TEX0_RGBA_DECAL,
    );
    pkt_ad(m, this, t, GS_TEX0_2);
    pkt_ad(m, this, 0xff00_0000_0008_0000, GS_FRAME_2);
    pkt_ad(m, this, 0x1bc_003f_c00a, GS_CLAMP_2);
    let power = m.r_u8(wk.wrapping_add(AI_POWER));
    pkt_ad(m, this, u64::from(power) << 32 | 0x68, GS_ALPHA_2);
    pkt_ad(m, this, 0x356, GS_PRIM);
    // One 32-pixel strip per 32 pixels of the scissor width; the count is
    // read again after every strip.
    let mut j: u32 = 0;
    while j < m.r_u32(this.wrapping_add(SCREFC_SCISSOR_R)) >> 5 {
        m.step();
        let bottom = m.r_u32(this.wrapping_add(SCREFC_SCISSOR_B));
        let top = m.r_u32(this.wrapping_add(SCREFC_SCISSOR_T));
        let x = j.wrapping_mul(32);
        let rows = u64::from(bottom.wrapping_sub(1)) << 48 | u64::from(top) << 32;
        pkt_ad(
            m,
            this,
            scissor_x(x, x.wrapping_add(31), rows),
            GS_SCISSOR_2,
        );
        for &(data, reg) in &SPRITE_SCREEN {
            pkt_ad(m, this, data, reg);
        }
        j += 1;
    }
    m.w_u32(wk.wrapping_add(AI_COUNT), 0);
    m.leave(clut);
}

/// `sceVu0InversMatrix(dst, src)`.
const INVERS_MATRIX: u32 = 0x103148;
/// `sceVu0ApplyMatrix(dst, matrix, src)`.
const APPLY_MATRIX: u32 = 0x103000;
/// `classRANDOM::next_table`.
const NEXT_TABLE: u32 = 0x2b00e0;

/// The Mersenne twister (`classRANDOM`): 624 state words, then the index
/// of the next one.
const RANDOM: u32 = 0x544840;
const RANDOM_INDEX: u32 = 0x545200;
const RANDOM_WORDS: u32 = 624;
/// The view matrix.
const VIEW_MATRIX: u32 = 0x4d39b0;
/// The default near clip distance (float).
const DEFAULT_CLIP_NEAR: u32 = 0x4e4820;
/// `"sizeof(SCREFC_LENS_FLARE) = %d\n"`.
const STR_LENS_FLARE_SIZE: u32 = 0x4a0750;

/// The next tempered word of the Mersenne twister.
fn rand_u32(m: &mut Mem<'_>) -> u32 {
    if m.r_u32(RANDOM_INDEX) >= RANDOM_WORDS {
        m.call(NEXT_TABLE, &[sx(RANDOM)], &[]);
    }
    let i = m.r_u32(RANDOM_INDEX);
    m.w_u32(RANDOM_INDEX, i.wrapping_add(1));
    let mut y = m.r_u32(RANDOM.wrapping_add(i << 2));
    y ^= y >> 11;
    y ^= (y << 7) & 0x9d2c_5680;
    y ^= (y << 15) & 0xefc6_0000;
    y ^= y >> 18;
    y
}

/// Stores into the fields of one effect work, by offset.
struct Work<'m, 'g> {
    m: &'m mut Mem<'g>,
    at: u32,
}

impl Work<'_, '_> {
    fn u8(&mut self, off: u32, v: u8) {
        self.m.w_u8(self.at.wrapping_add(off), v);
    }

    fn u16(&mut self, off: u32, v: u16) {
        self.m.w_u16(self.at.wrapping_add(off), v);
    }

    fn u32(&mut self, off: u32, v: u32) {
        self.m.w_u32(self.at.wrapping_add(off), v);
    }

    /// Stores a float constant.
    fn f32(&mut self, off: u32, v: f32) {
        self.u32(off, v.to_bits());
    }

    fn get_u8(&mut self, off: u32) -> u8 {
        self.m.r_u8(self.at.wrapping_add(off))
    }

    fn memset(&mut self, off: u32, byte: u8, n: u32) {
        let dst = self.at.wrapping_add(off);
        self.m
            .call(MEMSET, &[sx(dst), u64::from(byte), u64::from(n)], &[]);
    }

    /// Takes the view-space position at `off` to world space, through the
    /// inverse of the view matrix.
    fn to_world(&mut self, off: u32) {
        let pos = self.at.wrapping_add(off);
        let inv = self.m.enter(0x40);
        super::lcall(
            self.m,
            inv,
            0x40,
            INVERS_MATRIX,
            &[sx(inv), sx(VIEW_MATRIX)],
            &[],
        );
        super::lcall(
            self.m,
            inv,
            0x40,
            APPLY_MATRIX,
            &[sx(pos), sx(inv), sx(pos)],
            &[],
        );
        self.m.leave(inv);
    }
}

/// Random flare map (32 entries of 4 bytes at 0x3c, the second half the
/// mirror of the first) and shapes (10 entries of 0x18 bytes at 0xbc).
fn lens_flare_defaults(w: &mut Work<'_, '_>) {
    for i in 0..16u32 {
        w.m.step();
        let map = 0x3c + 4 * i;
        // alpha
        let alpha = (rand_u32(w.m) & 0xff) >> 3;
        w.u8(map, alpha as u8);
        if w.get_u8(map) < 16 {
            w.u8(map, 16);
        }
        // locate
        w.u8(map + 1, (i * 8) as u8);
        // scale
        let scale = rand_u32(w.m);
        w.u8(map + 3, scale as u8);
        let scale = w.get_u8(map + 3);
        if scale < 192 {
            w.u8(map + 3, scale >> 2);
        }
        if w.get_u8(map + 3) < 10 {
            w.u8(map + 3, 10);
        }
        // shape
        w.u8(map + 2, (i & 7) as u8);
        let mirror = 0x3c + 4 * (31 - i);
        for b in 0..4 {
            let v = w.get_u8(map + b);
            w.u8(mirror + b, v);
        }
        let locate = w.get_u8(mirror + 1);
        w.u8(mirror + 1, 0xff - locate);
    }
    // flare_num
    w.u32(0x38, 32);
    for i in 0..10u32 {
        w.m.step();
        let shape = 0xbc + 0x18 * i;
        let r = rand_u32(w.m) & 0xff;
        let g = rand_u32(w.m) & 0x7f;
        let b = rand_u32(w.m) & 0xff;
        let color = (r << 16).wrapping_add(g.wrapping_add(b << 8));
        w.u32(shape, color);
        let a = rand_u32(w.m) & 0xff;
        w.u32(shape + 4, color | a << 24);
        let a = rand_u32(w.m) & 0xff;
        w.u32(shape + 8, color | a << 24);
        w.u32(shape + 0xc, color);
        // radius
        let v = rand_u32(w.m) & 0x1f;
        w.u8(shape + 0x10, v as u8);
        let v = rand_u32(w.m) & 0x1f;
        w.u8(shape + 0x11, (v + 0x80) as u8);
        let v = rand_u32(w.m) & 0x1f;
        w.u8(shape + 0x12, (0xc0 - v) as u8);
        let v = rand_u32(w.m) & 0x1f;
        w.u8(shape + 0x13, (0xff - v) as u8);
        // detail, aspect
        let v = rand_u32(w.m) & 0xf;
        w.u8(shape + 0x14, (v + 6) as u8);
        let detail = if w.get_u8(shape + 0x14) < 11 { 6 } else { 24 };
        w.u8(shape + 0x14, detail);
        w.u8(shape + 0x15, 0);
    }
}

/// `init_work__11classSCREFCFP10SCREFC_HDRUc` at `0x2e3240` (5420 bytes), decomp `c_screfc/2e3240_init_work.cpp`.
///
/// Clears an effect work and fills in the default parameters of effect
/// `id`. The stores are by field offset; the effect structures are in the
/// decomp file.
pub fn init_work_2e3240(g: &mut dyn Guest, p0: u32, p1: u32, p2: u8) {
    let m = &mut Mem::with_args(g, &[sx(p0), sx(p1), u64::from(p2)], &[]);
    init_work(m, p1, p2);
}

pub(super) fn run_2e3240(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let work = int.get(1).copied().unwrap_or(0) as u32;
    let id = int.get(2).copied().unwrap_or(0) as u8;
    init_work(m, work, id);
    (0, Ps2F32::ZERO)
}

fn init_work(m: &mut Mem<'_>, work: u32, id: u8) {
    let mut w = Work { m, at: work };
    w.memset(0, 0, WORK_SIZE);
    w.u8(HDR_ID, id);
    w.u8(HDR_PRI, 0);
    w.u32(HDR_HASHCODE, 0);
    w.u8(HDR_ACTIVE, 1);
    w.u32(HDR_MODULE, 0);
    match id {
        1 => {
            w.u16(HDR_DATA_SIZE, data_words(0x4c));
            w.u16(HDR_ATTR, 0x6c0);
            w.u8(HDR_DISPLV, 0x1);
            let clip_near = w.m.r_u32(DEFAULT_CLIP_NEAR);
            w.u32(0x10, clip_near);
            w.u32(0x1c, 0x8);
            w.u32(0x20, 0x80808080);
            w.u32(0x24, 0xffffffff);
            w.f32(0x28, 5.0);
            w.u32(0x38, 0);
            w.u32(0x2c, 0x80808080);
            w.u32(0x30, 0x80808080);
            w.u32(0x34, 0x80808080);
        }
        2 => {
            w.u16(HDR_DATA_SIZE, data_words(0x2c));
            w.u8(HDR_DISPLV, 0x6);
            w.u32(0x18, 0x30000000);
            w.u32(0x10, 0x1);
            w.u32(0x14, 0x1);
            w.u32(0x1c, 0);
            w.u8(0x28, 0x80);
        }
        3 => {
            w.u16(HDR_DATA_SIZE, data_words(0x20));
            w.u8(HDR_DISPLV, 0xd);
            w.u8(HDR_PRI, 0x28);
            w.u32(0x1c, 0x80808080);
            w.f32(0x14, 3000.0);
            w.f32(0x10, 1000.0);
            w.u32(0x18, 0x2);
        }
        4 => {
            w.u16(HDR_DATA_SIZE, data_words(0x50));
            w.u16(HDR_ATTR, 0x20);
            w.u8(HDR_DISPLV, 0xd);
            w.u8(HDR_PRI, 0x2d);
            w.u32(0x24, 0x1);
            w.u32(0x28, 0x80808080);
            w.f32(0x14, 50.0);
            w.f32(0x18, 1000.0);
            w.f32(0x2c, 50.0);
            w.f32(0x30, 1000.0);
            w.f32(0x1c, 0.5);
            w.u32(0x20, 0x10);
            w.f32(0x34, 100.0);
            w.u32(0x38, 0);
            w.u32(0x3c, 0);
        }
        5 => {
            w.u16(HDR_DATA_SIZE, data_words(0x94));
            w.u16(HDR_ATTR, 0x20);
            w.u8(HDR_DISPLV, 0xd);
            w.u8(HDR_PRI, 0x20);
            w.f32(0x10, 500.0);
            w.f32(0x14, 4000.0);
            w.u32(0x68, 0x2);
            w.u32(0x18, 0x80ff4040);
            w.u32(0x1c, 0x80ffffff);
            w.u8(0x58, 0);
            w.u8(0x59, 0xff);
            w.u32(0x8c, 0x2);
            w.u8(0x6c, 0);
            w.u8(0x6d, 0x30);
            w.u8(0x7c, 0);
            w.u8(0x7d, 0xff);
        }
        6 => {
            w.u16(HDR_DATA_SIZE, data_words(0x24));
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0x10);
            w.u8(HDR_PRI, 0xff);
            w.u32(0x10, 0x40808080);
            w.u32(0x14, 0);
            w.u32(0x1c, 0);
            w.u32(0x18, 0);
            w.u32(0x20, 0);
        }
        7 => {
            w.u16(HDR_DATA_SIZE, data_words(0x80));
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0xd);
            w.u8(HDR_PRI, 0x1e);
            w.u32(0x18, 0xa0a0a0);
            w.u32(0x1c, 0x80808080);
            w.u32(0x20, 0x60808080);
            w.u32(0x24, 0xc);
            w.u8(0x35, 0x20);
            w.u32(0x2c, 0x64);
            w.u32(0x30, 0x64);
            w.u8(0x34, 0x80);
            w.u8(0x35, 0x20);
            w.u32(0x28, 0x1);
            w.u32(0x10, 0x5a);
            w.u32(0x14, 0x2d);
            w.u32(0x58, 0x2);
            w.u8(0x38, 0);
            w.u8(0x39, 0x80);
            w.u8(0x48, 0);
            w.u8(0x49, 0xff);
            w.memset(0x5c, 0x80, 0xa);
        }
        8 => {
            w.u16(HDR_DATA_SIZE, data_words(0x64));
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0xf);
            w.u32(0x34, 0x2);
            w.u8(0x14, 0);
            w.u8(0x15, 0x40);
            w.u8(0x24, 0);
            w.u8(0x25, 0xff);
            w.u32(0x38, 0);
            w.u32(0x10, 0x80808080);
            w.u32(0x3c, 0x4);
            w.u32(0x40, 0);
            w.u32(0x44, 0x10);
            w.u32(0x48, 0x5);
            w.u32(0x4c, 0);
            w.f32(0x50, 0.9);
            w.u8(0x54, 0xff);
            w.memset(0x58, 0x80, 0xa);
        }
        9 => {
            w.u16(HDR_DATA_SIZE, data_words(0x50));
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0xf);
            w.u32(0x34, 0x2);
            w.u8(0x14, 0);
            w.u8(0x15, 0x40);
            w.u8(0x24, 0);
            w.u8(0x25, 0xff);
            w.u32(0x38, 0);
            w.u32(0x10, 0x80404040);
            w.u32(0x3c, 0x3);
            w.u32(0x40, 0);
            w.memset(0x44, 0x80, 0xa);
        }
        10 => {
            w.u16(HDR_DATA_SIZE, data_words(0x48));
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0);
            w.u32(0x18, 0xa0000000);
            w.u32(0x1c, 0);
            w.u32(0x40, 0x2);
            w.u8(0x20, 0);
            w.u8(0x21, 0xff);
            w.u8(0x30, 0);
            w.u8(0x31, 0xff);
            w.u32(0x44, 0);
        }
        11 => {
            w.u16(HDR_DATA_SIZE, data_words(0x84));
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0xff);
            w.u32(0x20, 0x10808080);
            w.u32(0x10, 0);
            w.u32(0x1c, 0);
            w.u32(0x24, 0xc8);
            w.u32(0x28, 0x64);
            w.u32(0x7c, 0x2);
            w.u32(0x2c, 0x80000000);
            w.u32(0x30, 0x80ffffff);
            w.u8(0x6c, 0);
            w.u8(0x6d, 0xff);
            w.u32(0x80, 0x4);
        }
        12 => {
            w.u16(HDR_DATA_SIZE, data_words(0x2c));
            w.u16(HDR_ATTR, 0x20);
            w.u8(HDR_DISPLV, 0xd);
            w.u8(HDR_PRI, 0);
            w.u32(0x18, 0x80808080);
            w.u32(0x1c, 0x80808080);
            w.u32(0x20, 0x80808080);
            w.u32(0x24, 0);
            w.u32(0x10, 0xb4);
            w.u32(0x14, 0x1e);
            w.u32(0x28, 0);
        }
        13 => {
            w.u16(HDR_DATA_SIZE, data_words(0x7c));
            w.u8(HDR_DISPLV, 0xd);
            w.u8(HDR_PRI, 0x1);
            w.u32(0x20, 0x80ffffff);
            w.u32(0x24, 0);
            w.u32(0x10, 0);
            w.u32(0x14, 0);
            w.f32(0x18, 100.0);
            w.f32(0x1c, 1.0);
            w.to_world(0x10);
            w.f32(0x28, 100.0);
            w.u32(0x54, 0x2);
            w.u8(0x34, 0);
            w.u8(0x35, 0x80);
            w.u8(0x44, 0);
            w.u8(0x45, 0xff);
            w.u32(0x5c, 0x10);
            w.u32(0x60, 0x10);
            w.u32(0x64, 0);
            w.f32(0x68, 0.3);
            w.f32(0x6c, 0.1);
            w.f32(0x70, 0.2);
            w.f32(0x74, 1.0);
            w.u32(0x80, 0);
            w.u32(0x78, 0);
        }
        14 => {
            w.m.call(PRINTF, &[sx(STR_LENS_FLARE_SIZE), 0x1b0], &[]);
            w.u16(HDR_DATA_SIZE, data_words(0x1ac));
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0xa);
            w.u16(HDR_ATTR, 0);
            w.u32(0x10, 0);
            w.u32(0x14, 0);
            w.f32(0x18, 100.0);
            w.f32(0x1c, 1.0);
            w.to_world(0x10);
            w.u32(0x30, 0x2);
            w.u8(0x20, 0);
            w.u8(0x21, 0x80);
            w.u8(0x28, 0);
            w.u8(0x29, 0xff);
            w.u32(0x34, 0x10);
            w.u32(0x38, 0);
            lens_flare_defaults(&mut w);
        }
        15 => {
            w.u16(HDR_DATA_SIZE, data_words(0x50));
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0xf);
            w.u32(0x34, 0x2);
            w.u8(0x14, 0);
            w.u8(0x15, 0x80);
            w.u8(0x24, 0);
            w.u8(0x25, 0xff);
            w.u32(0x38, 0);
            w.u32(0x10, 0x80808080);
            w.u32(0x3c, 0x6);
            w.u32(0x40, 0);
            w.memset(0x44, 0x80, 0xa);
        }
        16 => {
            w.u16(HDR_DATA_SIZE, data_words(0x98));
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0x50);
            w.u32(0x10, 0);
            w.u32(0x64, 0x2);
            w.u32(0x14, 0x80000000);
            w.u32(0x18, 0x80ffffff);
            w.u8(0x54, 0);
            w.u8(0x55, 0xff);
            w.u32(0x88, 0x2);
            w.u8(0x68, 0x40);
            w.u8(0x69, 0x40);
            w.u8(0x78, 0);
            w.u8(0x79, 0xff);
            w.memset(0x8c, 0x80, 0xa);
        }
        17 => {
            w.u16(HDR_DATA_SIZE, data_words(0x5c));
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0x3c);
            w.u16(HDR_ATTR, 0x20);
            w.f32(0x24, 1000.0);
            w.f32(0x28, 3000.0);
            w.u32(0x20, 0x40808080);
            w.u32(0x10, 0x10);
            w.u32(0x14, 0x10);
            w.u32(0x18, 0);
            w.u32(0x1c, 0x10);
            w.u32(0x4c, 0x2);
            w.u8(0x2c, 0);
            w.u8(0x2d, 0x80);
            w.u8(0x3c, 0);
            w.u8(0x3d, 0xff);
            w.u32(0x50, 0x4);
            w.u32(0x54, 0x3);
            w.u32(0x58, 0);
        }
        18 => {
            w.u16(HDR_DATA_SIZE, data_words(0x70));
            w.u8(HDR_DISPLV, 0xa);
            w.u8(HDR_PRI, 0x3d);
            w.u16(HDR_ATTR, 0x1000);
            w.f32(0x28, 100.0);
            w.u32(0x20, 0x20804040);
            w.u32(0x24, 0x80b06040);
            w.u32(0x14, 0x20);
            w.u32(0x18, 0x20);
            w.u32(0x1c, 0x18);
            w.u32(0x54, 0x4);
            w.u32(0x58, 0x3);
            w.u32(0x5c, 0x1);
            w.u32(0x6c, 0x1);
            w.memset(0x60, 0x0, 0xa);
            w.u8(0x60, 0x80);
        }
        19 => {
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0x3d);
            w.u16(HDR_DATA_SIZE, data_words(0xbc));
            w.u32(0x10, 0);
            w.u32(0x64, 0x2);
            w.u32(0x14, 0x80000000);
            w.u32(0x18, 0x80ffffff);
            w.u8(0x54, 0);
            w.u8(0x55, 0xff);
            w.u32(0x88, 0x2);
            w.u8(0x68, 0);
            w.u8(0x69, 0x80);
            w.u8(0x78, 0);
            w.u8(0x79, 0xff);
            w.memset(0x8c, 0x80, 0xa);
            w.u32(0x98, 0x4);
            w.u32(0xa8, 0);
            w.f32(0xac, 1.0);
            w.f32(0xa4, 1.0);
            w.f32(0x9c, 0.25);
            w.f32(0xa0, 0.5);
            w.u32(0xc0, 0);
            w.u32(0xc4, 0);
            w.u32(0xc8, 0);
            w.f32(0xcc, 0.5);
            w.u32(0xe0, 0);
            w.u32(0xe4, 0);
            w.u32(0xe8, 0);
            let seed = rand_u32(w.m);
            w.u32(0xb0, seed);
            w.u32(0xb4, 0);
            w.f32(0xb8, 0.2);
        }
        20 => {
            w.u16(HDR_DATA_SIZE, data_words(0x18));
            w.u16(HDR_ATTR, 0x8000);
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0xff);
            w.f32(0x20, 1.0);
            w.u32(0x10, 0x32);
            w.u32(0x1c, 0);
            w.u32(0x14, 0x80808080);
        }
        21 => {
            w.u16(HDR_DATA_SIZE, data_words(0x20));
            w.u16(HDR_ATTR, 0);
            w.u8(HDR_DISPLV, 0xf);
            w.u8(HDR_PRI, 0x40);
            w.f32(0x10, 1.0);
            w.f32(0x14, 1.0);
            w.f32(0x18, 1.0);
            w.u32(0x1c, 0x80808080);
        }
        22 => {
            w.u16(HDR_DATA_SIZE, data_words(0x50));
            w.u16(HDR_ATTR, 0x8000);
            w.u8(HDR_DISPLV, 0xf);
            w.u32(0x30, 0x2);
            w.u8(0x10, 0);
            w.u8(0x11, 0x80);
            w.u8(0x20, 0);
            w.u8(0x21, 0xff);
            w.u32(0x44, 0x73737373);
            w.u32(0x48, 0x20202020);
            w.u8(0x4d, 0x80);
            w.memset(0x34, 0x80, 0x10);
        }
        23 => {
            w.u16(HDR_DATA_SIZE, data_words(0xb8));
            w.u16(HDR_ATTR, 0x20);
            w.u8(HDR_DISPLV, 0xf);
            w.f32(0x10, 500.0);
            w.f32(0x14, 4000.0);
            w.u32(0x38, 0x2);
            w.u8(0x18, 0x80);
            w.u8(0x19, 0x20);
            w.u8(0x28, 0);
            w.u8(0x29, 0xff);
            w.u32(0x8c, 0x7);
            w.u32(0x3c, 0);
            w.u32(0x40, 0x463600);
            w.u32(0x44, 0x2b7f00);
            w.u32(0x48, 0xaea0);
            w.u32(0x4c, 0x9cd9);
            w.u32(0x50, 0xfd);
            w.u32(0x54, 0xffffff);
            w.u8(0x7c, 0);
            w.u8(0x7d, 0x36);
            w.u8(0x7e, 0x60);
            w.u8(0x7f, 0xa2);
            w.u8(0x80, 0xc1);
            w.u8(0x81, 0xe0);
            w.u8(0x82, 0xff);
            w.u32(0x90, 0x10);
            w.memset(0x94, 0xff, 0x10);
            w.memset(0xa4, 0x6c, 0x10);
            w.u8(0xad, 0);
            w.u32(0xb4, 0x8808080);
        }
        _ => {}
    }
}

/// What `set_data` fixes up in the header of a loaded work, by effect id:
/// (id, offset of `___DATA_END___`, attr to set).
const LOADED_WORK: [(u8, u32, Option<u16>); 21] = [
    (1, 0x4c, Some(0x6c0)),
    (2, 0x2c, None),
    (3, 0x20, None),
    (4, 0x50, Some(0x20)),
    (5, 0x94, Some(0x20)),
    (6, 0x24, Some(0)),
    (7, 0x80, Some(0)),
    (8, 0x64, Some(0)),
    (9, 0x50, Some(0)),
    (10, 0x48, None),
    (11, 0x84, None),
    (12, 0x2c, Some(0x20)),
    (13, 0x7c, None),
    (14, 0x1ac, None),
    (15, 0x50, Some(0)),
    (16, 0x98, Some(0)),
    (17, 0x5c, Some(0x20)),
    (18, 0x70, Some(0x1000)),
    (19, 0xbc, Some(0)),
    (21, 0x20, Some(0)),
    (23, 0xb8, Some(0x1020)),
];

/// `set_data__11classSCREFCFPUc` at `0x2e5940` (1952 bytes), decomp `c_screfc/2e5940_set_data.cpp`.
///
/// Loads the effect works from a data buffer, converting the older formats.
pub fn set_data_2e5940(g: &mut dyn Guest, p0: u32, p1: u32) {
    let m = &mut Mem::with_args(g, &[sx(p0), sx(p1)], &[]);
    set_data(m, p0, p1);
}

pub(super) fn run_2e5940(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let this = int.first().copied().unwrap_or(0) as u32;
    let buf = int.get(1).copied().unwrap_or(0) as u32;
    set_data(m, this, buf);
    (0, Ps2F32::ZERO)
}

/// Copies the payload the buffer's header describes (offset at +4, size at
/// +8) to `dst`.
fn copy_payload(m: &mut Mem<'_>, dst: u32, buf: u32) {
    let ofs = m.r_u32(buf.wrapping_add(4));
    let size = m.r_u32(buf.wrapping_add(8));
    m.call(MEMCPY, &[sx(dst), sx(buf.wrapping_add(ofs)), sx(size)], &[]);
}

fn set_data(m: &mut Mem<'_>, this: u32, buf: u32) {
    for i in 0..WORK_COUNT {
        let work = this.wrapping_add(i * WORK_SIZE);
        if m.r_u8(work.wrapping_add(HDR_ID)) != 0 {
            let module = m.r_u32(work.wrapping_add(HDR_MODULE));
            if module != 0 {
                free_module(m, this, module);
            }
            m.w_u32(work.wrapping_add(HDR_MODULE), 0);
        }
    }
    for i in 0..SCREFC_MODULE_COUNT {
        let slot = this.wrapping_add(SCREFC_MODULE + 4 * i);
        let module = m.r_u32(slot);
        if module != 0 {
            free_module(m, this, module);
        }
        m.w_u32(slot, 0);
    }
    m.w_u8(this.wrapping_add(SCREFC_FLAG_7846), 1);
    m.w_u8(this.wrapping_add(SCREFC_FLAG_7844), 0);
    m.w_u8(this.wrapping_add(SCREFC_FLAG_7845), 0);

    let ver = m.r_u8(buf);
    if ver < 128 {
        return;
    }
    if ver == 128 {
        // 16 works of 0x3e8 bytes: an 8-byte header, then the data.
        copy_payload(m, SCRATCHPAD, buf);
        for i in 0..WORK_COUNT {
            let work = this.wrapping_add(i * WORK_SIZE);
            m.w_u8(work.wrapping_add(HDR_ACTIVE), 1);
            let old = SCRATCHPAD + i * 0x3e8 + 8;
            m.call(
                MEMCPY,
                &[sx(work.wrapping_add(HDR_SIZE)), sx(old), 0xf8],
                &[],
            );
        }
    } else if ver < 132 {
        // 16 works of 0x3d0 bytes.
        copy_payload(m, SCRATCHPAD, buf);
        for i in 0..WORK_COUNT {
            let work = this.wrapping_add(i * WORK_SIZE);
            m.call(MEMCPY, &[sx(work), sx(SCRATCHPAD + i * 0x3d0), 0x200], &[]);
        }
        if m.r_u8(buf) < 131 {
            // The edge antialiase work changed: back to its defaults.
            let found = (0..WORK_COUNT)
                .map(|i| this.wrapping_add(i * WORK_SIZE))
                .find(|&work| m.r_u8(work.wrapping_add(HDR_ID)) == 10);
            if let Some(work) = found {
                m.call(INIT_WORK, &[sx(this), sx(work), 10], &[]);
            }
        } else {
            for i in 0..WORK_COUNT {
                let work = this.wrapping_add(i * WORK_SIZE);
                // Light glare: cover_scale.
                if m.r_u8(work.wrapping_add(HDR_ID)) == 13 && m.r_u32(work.wrapping_add(0x60)) == 0
                {
                    m.w_u32(work.wrapping_add(0x60), 16);
                }
                // Edge detect: object_id[8], thick_h, thick_v, type.
                if m.r_u8(work.wrapping_add(HDR_ID)) == 2 {
                    m.w_u8(work.wrapping_add(0x28), 0x80);
                    m.w_u32(work.wrapping_add(0x10), 1);
                    m.w_u32(work.wrapping_add(0x14), 1);
                    m.w_u32(work.wrapping_add(0x1c), 0);
                }
                m.w_u32(work.wrapping_add(HDR_HASHCODE), 0);
            }
        }
    } else if ver < 133 {
        copy_payload(m, this, buf);
        for i in 0..WORK_COUNT {
            let work = this.wrapping_add(i * WORK_SIZE);
            // Color correction: object_id.
            if m.r_u8(work.wrapping_add(HDR_ID)) == 16 {
                m.call(MEMSET, &[sx(work.wrapping_add(0x8c)), 0x80, 10], &[]);
            }
        }
    } else {
        copy_payload(m, this, buf);
    }

    for i in 0..WORK_COUNT {
        let work = this.wrapping_add(i * WORK_SIZE);
        m.w_u32(work.wrapping_add(HDR_HASHCODE), 0);
        m.w_u32(work.wrapping_add(HDR_MODULE), 0);
        m.w_u16(work.wrapping_add(HDR_DATA_SIZE), 0);
        let id = m.r_u8(work.wrapping_add(HDR_ID));
        let Some(&(_, end, attr)) = LOADED_WORK.iter().find(|e| e.0 == id) else {
            continue;
        };
        m.w_u16(work.wrapping_add(HDR_DATA_SIZE), data_words(end));
        if id == 1 {
            let words = m.r_u16(work.wrapping_add(HDR_DATA_SIZE));
            m.call(PRINTF, &[sx(STR_BASE_SIZE), u64::from(words)], &[]);
        }
        if let Some(attr) = attr {
            m.w_u16(work.wrapping_add(HDR_ATTR), attr);
        }
        match id {
            // Light glare: angle.
            13 => m.w_u32(work.wrapping_add(0x80), 0),
            // Procedural mist: offset, old, wind.
            19 => {
                for o in (0xc0..0xf0).step_by(4) {
                    let v = if o == 0xcc { 0x3f00_0000 } else { 0 };
                    m.w_u32(work.wrapping_add(o), v);
                }
            }
            _ => {}
        }
    }
}
