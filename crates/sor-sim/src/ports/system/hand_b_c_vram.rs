//! Hand port of `classVRAM::alloc`, which the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `Mapping_oim_clut(image_adrs, v_adrs, num, mode)`.
const MAPPING_OIM_CLUT: u32 = 0x12e850;
/// `Injection_clut(TEX_INFO *, OIM_HEADER *)`.
const INJECTION_CLUT: u32 = 0x12e3a0;
/// `classVRAM::tex_trans_set(FRAME_INFO *, TEX_INFO *, unsigned int)`.
const TEX_TRANS_SET_PICTURE: u32 = 0x12ebc0;
/// `classVRAM::tex_trans_set(FRAME_INFO *, _TEX_INFO_HEAD *)`.
const TEX_TRANS_SET_HEAD: u32 = 0x12ee10;
const SCE_GS_SET_DEF_LOAD_IMAGE: u32 = 0x1014e0;
const SCE_GS_SYNC_PATH: u32 = 0x1011c8;
const FLUSH_CACHE: u32 = 0x10ef60;
const SCE_GS_EXEC_LOAD_IMAGE: u32 = 0x1016c8;
/// The `sceGsLoadImage` packet every direct load is built in.
const LOAD_IMAGE_PACKET: u32 = 0x4be200;

// classVRAM
const VRAM_CLUT_FRAME: u32 = 0x460;
const VRAM_HEAD_BUF: u32 = 0x488;
const VRAM_INFO_BUF: u32 = 0x1088;
const VRAM_INFO_BUF_END: u32 = 0x1c88;
const CLUT_MAN_SIZE: u32 = 8;
const CM_BASE_ADR: u32 = 0x0;
const CM_OFS: u32 = 0x2;

// FRAME_INFO
const FRAME_INFO_SIZE: u32 = 0x70;
const FI_BE_FLG: u32 = 0x0;
const FI_ID: u32 = 0x1;
const FI_PIX_ADR: u32 = 0x8;
const FI_PIX_ADR_S: u32 = 0xc;
const FI_FRACTION_SIZE: u32 = 0x10;
const FI_CF_NO: u32 = 0x14;
const FI_FIRST_HEAD: u32 = 0x2c;
const FI_TAIL_HEAD: u32 = 0x30;

// _TEX_INFO_HEAD
const HEAD_SIZE: u32 = 0x18;
const HEAD_KIND: u32 = 0x0;
const HEAD_ATTRIBUTE: u32 = 0x4;
const HEAD_PIX_NUM: u32 = 0x6;
const HEAD_PIX_IMAGE: u32 = 0x8;
const HEAD_TEX_PAGE_NUM: u32 = 0xc;
const HEAD_TEX_INFO: u32 = 0x10;
const HEAD_NEXT: u32 = 0x14;

// TEX_INFO
const TEX_INFO_SIZE: u32 = 0x18;
const TI_TEX0: u32 = 0x0;
const TI_PIX_ADR: u32 = 0x8;
const TI_PSM: u32 = 0xa;
const TI_WIDTH: u32 = 0xb;
const TI_HEIGHT: u32 = 0xc;
const TI_CLUT_NUM: u32 = 0xd;
const TI_CLUT_ADR: u32 = 0xe;
const TI_ATTRIBUTE: u32 = 0x10;
const TI_MIP_NUM: u32 = 0x11;
const TI_MIP_OFS: u32 = 0x12;
const TI_HEAD: u32 = 0x14;

// OIM_HEADER, PIX_HEADER, CLUT_HEADER
const OH_PIX_NUM: u32 = 0xb;
const OH_TRANS_FLG: u32 = 0xd;
const OH_TRANS_PAGE: u32 = 0xe;
const OIM_HEADER_SIZE: u32 = 0x10;
const PIX_HEADER_SIZE: u32 = 0x10;
const PH_OFS: u32 = 0x0;
const PH_SIZE: u32 = 0x4;
const PH_WIDTH: u32 = 0x8;
const PH_HEIGHT: u32 = 0x9;
const PH_DEPTH: u32 = 0xa;
const PH_MIPMAP_LEVEL: u32 = 0xb;
const PH_USE_CLUT_GROUP: u32 = 0xc;
const CLUT_HEADER_SIZE: u32 = 0x10;
const CH_OFS: u32 = 0x0;
const CH_HEIGHT: u32 = 0x9;

/// Pictures of at least this many bytes take whole pages of their own.
const WHOLE_PAGE_BYTES: u32 = 0x2000;
/// First CLUT block address of the swizzled area.
const CLUT_AREA_END: u32 = 7584;

/// How the palette of a pixel format is laid out.
enum ClutKind {
    /// 16 entries: `Mapping_oim_clut` mode 0.
    Colours16,
    /// 256 entries: mode 1.
    Colours256,
    None,
}

fn clut_kind(depth: u8) -> ClutKind {
    match depth {
        0x14 | 0x24 | 0x2c => ClutKind::Colours16,
        0x13 | 0x1b => ClutKind::Colours256,
        _ => ClutKind::None,
    }
}

/// `(1 << width_bits) >> 6` as the TEX0 buffer-width field holds it.
fn buffer_width(width_bits: u8) -> u64 {
    i64::from((1u32 << (width_bits & 31)) as i32 >> 6) as u64
}

/// `alloc__9classVRAMFPvUcUiUi` at `0x12f1d0` (2776 bytes), decomp `c_vram/12f1d0_alloc.cpp`.
///
/// Registers an OIM texture file in a VRAM frame and returns its first
/// `TEX_INFO`. A texture the frame already holds has its pixels and cluts
/// sent again in place.
pub fn alloc_12f1d0(g: &mut dyn Guest, p0: u32, p1: u32, p2: u8, p3: u32, p4: u32) -> u32 {
    let m = &mut Mem::new(g);
    alloc(m, p0, p1, p2, p3, p4)
}

pub(super) fn run_12f1d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let arg = |i: usize| int.get(i).copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    let handle = alloc(m, arg(0), arg(1), arg(2) as u8, arg(3), arg(4));
    (sx(handle), Ps2F32::ZERO)
}

/// Sends one picture to VRAM at once.
fn load_image(m: &mut Mem<'_>, oim: u32, pix_header: u32, tex_info: u32) {
    let width = 1u32 << (m.r_u8(pix_header.wrapping_add(PH_WIDTH)) & 31);
    let height = 1u32 << (m.r_u8(pix_header.wrapping_add(PH_HEIGHT)) & 31);
    let pixels = oim.wrapping_add(m.r_u32(pix_header.wrapping_add(PH_OFS)));
    let page = m.r_i16(tex_info.wrapping_add(TI_PIX_ADR));
    let buffer_width = if width >> 6 == 0 { 1 } else { width >> 6 };
    let depth = m.r_u8(pix_header.wrapping_add(PH_DEPTH));
    m.call(
        SCE_GS_SET_DEF_LOAD_IMAGE,
        &[
            sx(LOAD_IMAGE_PACKET),
            page as i64 as u64,
            buffer_width as i16 as i64 as u64,
            u64::from(depth),
            0,
            0,
            width as i16 as i64 as u64,
            height as i16 as i64 as u64,
        ],
        &[],
    );
    m.call(SCE_GS_SYNC_PATH, &[0, 0], &[]);
    m.call(FLUSH_CACHE, &[0], &[]);
    m.call(
        SCE_GS_EXEC_LOAD_IMAGE,
        &[sx(LOAD_IMAGE_PACKET), sx(pixels)],
        &[],
    );
    m.call(SCE_GS_SYNC_PATH, &[0, 0], &[]);
}

/// The frame with id `frame`, or the first unused one.
fn frame_search(m: &mut Mem<'_>, vram: u32, frame: u8) -> u32 {
    let mut fi = vram;
    while m.r_u8(fi.wrapping_add(FI_BE_FLG)) != 0 && m.r_u8(fi.wrapping_add(FI_ID)) != frame {
        m.step();
        fi = fi.wrapping_add(FRAME_INFO_SIZE);
    }
    fi
}

/// The head of texture `kind` in a frame's list, or null.
fn head_search(m: &mut Mem<'_>, frame_info: u32, kind: u32) -> u32 {
    let mut head = m.r_u32(frame_info.wrapping_add(FI_FIRST_HEAD));
    while head != 0 {
        m.step();
        // The original compares the low 24 bits with the whole register.
        if m.r_u32(head.wrapping_add(HEAD_KIND)) & 0x00ff_ffff == kind {
            return head;
        }
        head = m.r_u32(head.wrapping_add(HEAD_NEXT));
    }
    0
}

/// Takes a free head and appends it to the frame's list; null if all are used.
fn head_get(m: &mut Mem<'_>, vram: u32, frame_info: u32) -> u32 {
    let end = vram.wrapping_add(VRAM_INFO_BUF);
    let mut head = vram.wrapping_add(VRAM_HEAD_BUF);
    loop {
        m.step();
        if m.r_u16(head.wrapping_add(HEAD_ATTRIBUTE)) & 1 == 0 {
            m.w_u16(head.wrapping_add(HEAD_ATTRIBUTE), 1);
            m.w_u32(head.wrapping_add(HEAD_NEXT), 0);
            let tail = m.r_u32(frame_info.wrapping_add(FI_TAIL_HEAD));
            m.w_u32(tail.wrapping_add(HEAD_NEXT), head);
            m.w_u32(frame_info.wrapping_add(FI_TAIL_HEAD), head);
            return head;
        }
        head = head.wrapping_add(HEAD_SIZE);
        if sx(head) >= sx(end) {
            return 0;
        }
    }
}

/// The first of `num` free `TEX_INFO` entries in a row; null if there is no
/// such run.
fn info_get(m: &mut Mem<'_>, vram: u32, num: u8) -> u32 {
    let end = vram.wrapping_add(VRAM_INFO_BUF_END);
    let mut info = vram.wrapping_add(VRAM_INFO_BUF);
    let mut wanted = u32::from(num);
    loop {
        m.step();
        if m.r_u8(info.wrapping_add(TI_ATTRIBUTE)) & 1 == 0 {
            wanted = wanted.wrapping_sub(1);
            if wanted == 0 {
                return info
                    .wrapping_sub(u32::from(num) * TEX_INFO_SIZE)
                    .wrapping_add(TEX_INFO_SIZE);
            }
        } else {
            wanted = u32::from(num);
        }
        info = info.wrapping_add(TEX_INFO_SIZE);
        if sx(info) >= sx(end) {
            return 0;
        }
    }
}

/// CLUT address for the next 16-colour palette of a clut frame.
fn clut_adr4(base: u16, ofs: u16) -> u16 {
    let (base, ofs) = (u32::from(base), u32::from(ofs));
    if base < CLUT_AREA_END {
        let ofs = ofs + (((base & 0xf8) >> 1) | (base & 3));
        if ofs < 0x80 {
            ((((ofs << 1) & 0xfff8) + 0x1d04) + (ofs & 3)) as u16
        } else {
            (ofs + 0x1d20) as u16
        }
    } else {
        (base + ofs) as u16
    }
}

/// CLUT address for the next 256-colour palette, `ofs` in units of four
/// 16-colour palettes.
fn clut_adr8(base: u16, ofs: u32) -> u16 {
    let base = u32::from(base);
    let ofs = ofs << 2;
    if base < CLUT_AREA_END {
        let ofs = ofs + ((base & 0xf8) >> 1);
        if ofs < 0x80 {
            (((ofs << 1) & 0xfff8) + 0x1d04) as u16
        } else {
            (ofs + 0x1d20) as u16
        }
    } else {
        (base + ofs) as u16
    }
}

/// TEX0 of a top-level picture without its CLUT fields.
fn tex0_base(m: &mut Mem<'_>, tex_info: u32) -> u64 {
    let width = m.r_u8(tex_info.wrapping_add(TI_WIDTH));
    let psm = u64::from(m.r_u8(tex_info.wrapping_add(TI_PSM)));
    let height = u64::from(m.r_u8(tex_info.wrapping_add(TI_HEIGHT)));
    let page = u64::from(m.r_u16(tex_info.wrapping_add(TI_PIX_ADR)));
    (height << 30)
        | (u64::from(width) << 26)
        | (psm << 20)
        | page
        | (buffer_width(width) << 14)
        | (4 << 32)
}

/// Re-sends a texture the frame already holds.
fn reload(m: &mut Mem<'_>, oim: u32, head: u32, clut_pack: bool) {
    let mut pix_num = m.r_u8(oim.wrapping_add(OH_PIX_NUM));
    let mut pix_header = oim.wrapping_add(OIM_HEADER_SIZE);
    let mut clut_header = pix_header.wrapping_add(u32::from(pix_num) * PIX_HEADER_SIZE);
    let mut tex_info = m.r_u32(head.wrapping_add(HEAD_TEX_INFO));
    let mut clut_adr = u32::from(m.r_u16(tex_info.wrapping_add(TI_CLUT_ADR)));
    let mut clut_group: i32 = -1;
    while pix_num != 0 {
        m.step();
        let width = m.r_u8(pix_header.wrapping_add(PH_WIDTH));
        m.w_u8(tex_info.wrapping_add(TI_WIDTH), width);
        let height = m.r_u8(pix_header.wrapping_add(PH_HEIGHT));
        m.w_u8(tex_info.wrapping_add(TI_HEIGHT), height);
        let depth = m.r_u8(pix_header.wrapping_add(PH_DEPTH));
        m.w_u8(tex_info.wrapping_add(TI_PSM), depth);
        if clut_pack {
            m.call(INJECTION_CLUT, &[sx(tex_info), sx(oim)], &[]);
        } else {
            while clut_group < i32::from(m.r_u8(pix_header.wrapping_add(PH_USE_CLUT_GROUP))) {
                m.step();
                m.w_u16(tex_info.wrapping_add(TI_CLUT_ADR), clut_adr as u16);
                let image = oim.wrapping_add(m.r_u32(clut_header.wrapping_add(CH_OFS)));
                let depth = m.r_u8(pix_header.wrapping_add(PH_DEPTH));
                let num = u32::from(m.r_u8(clut_header.wrapping_add(CH_HEIGHT)));
                let v_adrs = u64::from(m.r_u16(tex_info.wrapping_add(TI_CLUT_ADR)));
                let used = match clut_kind(depth) {
                    ClutKind::Colours256 => {
                        m.call(
                            MAPPING_OIM_CLUT,
                            &[sx(image), v_adrs, u64::from(num), 1],
                            &[],
                        );
                        num << 2
                    }
                    ClutKind::Colours16 => {
                        m.call(
                            MAPPING_OIM_CLUT,
                            &[sx(image), v_adrs, u64::from(num), 0],
                            &[],
                        );
                        num
                    }
                    ClutKind::None => 0,
                };
                let clut_num = m.r_u8(clut_header.wrapping_add(CH_HEIGHT));
                m.w_u8(tex_info.wrapping_add(TI_CLUT_NUM), clut_num);
                clut_group += 1;
                clut_adr = clut_adr.wrapping_add(used);
                clut_header = clut_header.wrapping_add(CLUT_HEADER_SIZE);
            }
        }
        load_image(m, oim, pix_header, tex_info);
        let kept = m.r_u64(tex_info.wrapping_add(TI_TEX0)) & 0xffff_fffc_0000_0000;
        let tex0 = kept | tex0_base(m, tex_info);
        pix_header = pix_header.wrapping_add(PIX_HEADER_SIZE);
        pix_num = pix_num.wrapping_sub(1);
        m.w_u64(tex_info.wrapping_add(TI_TEX0), tex0);
        tex_info = tex_info.wrapping_add(TEX_INFO_SIZE);
    }
}

fn alloc(m: &mut Mem<'_>, vram: u32, oim: u32, frame: u8, kind: u32, alloc_type: u32) -> u32 {
    let mut pix_num = m.r_u8(oim.wrapping_add(OH_PIX_NUM));
    let clut_pack = alloc_type & 0xf0 != 0;
    let mode = alloc_type & 0xf;
    let mut pix_header = oim.wrapping_add(OIM_HEADER_SIZE);
    let mut clut_header = pix_header.wrapping_add(u32::from(pix_num) * PIX_HEADER_SIZE);
    let frame_info = frame_search(m, vram, frame);

    let found = head_search(m, frame_info, kind);
    if found != 0 {
        if mode != 2 {
            reload(m, oim, found, clut_pack);
        }
        return m.r_u32(found.wrapping_add(HEAD_TEX_INFO));
    }

    let head = head_get(m, vram, frame_info);
    m.w_u16(head.wrapping_add(HEAD_PIX_NUM), u16::from(pix_num));
    m.w_u32(
        head.wrapping_add(HEAD_KIND),
        (kind & 0x00ff_ffff) | (u32::from(frame) << 24),
    );
    let mut tex_info = info_get(m, vram, pix_num);
    m.w_u32(head.wrapping_add(HEAD_TEX_INFO), tex_info);
    // Mipmap levels fill the run from its top, top-level pictures from its bottom.
    let mut next_mip = tex_info
        .wrapping_add(u32::from(pix_num) * TEX_INFO_SIZE)
        .wrapping_sub(TEX_INFO_SIZE);
    let mut next_top = tex_info;
    if mode == 1 {
        let pixels = oim.wrapping_add(m.r_u32(pix_header.wrapping_add(PH_OFS)));
        m.w_u32(head.wrapping_add(HEAD_PIX_IMAGE), pixels);
        let pages = u32::from(m.r_u8(oim.wrapping_add(OH_TRANS_PAGE)));
        m.w_u32(head.wrapping_add(HEAD_TEX_PAGE_NUM), pages);
    }

    let mut clut_group: i32 = -1;
    let mut clut_adr: u16 = 0;
    let mut clut_num: u8 = 0;
    while pix_num != 0 {
        m.step();
        let bytes = m.r_u32(pix_header.wrapping_add(PH_SIZE));
        let pages = bytes >> 8;
        let shares_page = bytes < WHOLE_PAGE_BYTES;
        let mut page;
        if shares_page {
            let fraction = m.r_u32(frame_info.wrapping_add(FI_FRACTION_SIZE));
            let align = pages.wrapping_sub(1);
            let start = fraction.wrapping_add(align) & !align;
            if fraction == 0 || start.wrapping_add(pages) >= 0x21 {
                page = m.r_u32(frame_info.wrapping_add(FI_PIX_ADR));
                m.w_u32(frame_info.wrapping_add(FI_PIX_ADR_S), page);
                let next = m.r_u32(frame_info.wrapping_add(FI_PIX_ADR));
                m.w_u32(frame_info.wrapping_add(FI_PIX_ADR), next.wrapping_add(0x20));
            } else {
                page = m
                    .r_u32(frame_info.wrapping_add(FI_PIX_ADR_S))
                    .wrapping_add(align)
                    & !align;
            }
            m.w_u32(
                frame_info.wrapping_add(FI_FRACTION_SIZE),
                start.wrapping_add(pages) & 0x1f,
            );
        } else {
            page = m.r_u32(frame_info.wrapping_add(FI_PIX_ADR));
        }

        let is_mip = m.r_u8(pix_header.wrapping_add(PH_MIPMAP_LEVEL)) != 0;
        if is_mip {
            let attribute = m.r_u8(tex_info.wrapping_add(TI_ATTRIBUTE));
            if attribute & 4 == 0 {
                m.w_u8(tex_info.wrapping_add(TI_ATTRIBUTE), attribute | 2);
            }
            tex_info = next_mip;
            next_mip = next_mip.wrapping_sub(TEX_INFO_SIZE);
        } else {
            tex_info = next_top;
            next_top = next_top.wrapping_add(TEX_INFO_SIZE);
        }
        m.w_u8(tex_info.wrapping_add(TI_ATTRIBUTE), 1);
        if m.r_u8(pix_header.wrapping_add(PH_MIPMAP_LEVEL)) != 0 {
            let attribute = m.r_u8(tex_info.wrapping_add(TI_ATTRIBUTE));
            m.w_u8(tex_info.wrapping_add(TI_ATTRIBUTE), attribute | 4);
        }
        let width = m.r_u8(pix_header.wrapping_add(PH_WIDTH));
        m.w_u8(tex_info.wrapping_add(TI_WIDTH), width);
        let height = m.r_u8(pix_header.wrapping_add(PH_HEIGHT));
        m.w_u8(tex_info.wrapping_add(TI_HEIGHT), height);
        let depth = m.r_u8(pix_header.wrapping_add(PH_DEPTH));
        m.w_u8(tex_info.wrapping_add(TI_PSM), depth);
        m.w_u8(tex_info.wrapping_add(TI_MIP_NUM), 0);
        m.w_u16(tex_info.wrapping_add(TI_MIP_OFS), 0);
        m.w_u16(tex_info.wrapping_add(TI_PIX_ADR), page as u16);
        m.w_u32(tex_info.wrapping_add(TI_HEAD), head);
        m.w_u16(tex_info.wrapping_add(TI_CLUT_ADR), clut_adr);
        m.w_u8(tex_info.wrapping_add(TI_CLUT_NUM), clut_num);

        if clut_pack {
            m.call(INJECTION_CLUT, &[sx(tex_info), sx(oim)], &[]);
        } else {
            while clut_group < i32::from(m.r_u8(pix_header.wrapping_add(PH_USE_CLUT_GROUP))) {
                m.step();
                let clut_frame = m.r_u32(frame_info.wrapping_add(FI_CF_NO));
                let image = oim.wrapping_add(m.r_u32(clut_header.wrapping_add(CH_OFS)));
                let depth = m.r_u8(pix_header.wrapping_add(PH_DEPTH));
                let num = u32::from(m.r_u8(clut_header.wrapping_add(CH_HEIGHT)));
                let clut_man = vram
                    .wrapping_add(clut_frame.wrapping_mul(CLUT_MAN_SIZE))
                    .wrapping_add(VRAM_CLUT_FRAME);
                clut_adr = 0;
                match clut_kind(depth) {
                    ClutKind::Colours16 => {
                        let base = m.r_u16(clut_man.wrapping_add(CM_BASE_ADR));
                        let ofs = m.r_u16(clut_man.wrapping_add(CM_OFS));
                        clut_adr = clut_adr4(base, ofs);
                        let ofs = m.r_u16(clut_man.wrapping_add(CM_OFS));
                        m.w_u16(clut_man.wrapping_add(CM_OFS), ofs.wrapping_add(num as u16));
                        m.call(
                            MAPPING_OIM_CLUT,
                            &[sx(image), u64::from(clut_adr), u64::from(num), 0],
                            &[],
                        );
                    }
                    ClutKind::Colours256 => {
                        let ofs = (u32::from(m.r_u16(clut_man.wrapping_add(CM_OFS))) + 3) >> 2;
                        let base = m.r_u16(clut_man.wrapping_add(CM_BASE_ADR));
                        clut_adr = clut_adr8(base, ofs);
                        m.w_u16(clut_man.wrapping_add(CM_OFS), ((ofs + num) << 2) as u16);
                        m.call(
                            MAPPING_OIM_CLUT,
                            &[sx(image), u64::from(clut_adr), u64::from(num), 1],
                            &[],
                        );
                    }
                    ClutKind::None => {}
                }
                m.w_u16(tex_info.wrapping_add(TI_CLUT_ADR), clut_adr);
                clut_num = m.r_u8(clut_header.wrapping_add(CH_HEIGHT));
                clut_group += 1;
                m.w_u8(tex_info.wrapping_add(TI_CLUT_NUM), clut_num);
                clut_header = clut_header.wrapping_add(CLUT_HEADER_SIZE);
            }
        }

        match mode {
            0 => load_image(m, oim, pix_header, tex_info),
            1 => {
                if m.r_u8(oim.wrapping_add(OH_TRANS_FLG)) == 0 {
                    let pixels = oim.wrapping_add(m.r_u32(pix_header.wrapping_add(PH_OFS)));
                    m.call(
                        TEX_TRANS_SET_PICTURE,
                        &[sx(vram), sx(frame_info), sx(tex_info), sx(pixels)],
                        &[],
                    );
                }
            }
            _ => {}
        }

        let mip_level = m.r_u8(pix_header.wrapping_add(PH_MIPMAP_LEVEL));
        if mip_level != 0 {
            // The top-level picture the level belongs to is the last one taken.
            let top = next_top.wrapping_sub(TEX_INFO_SIZE);
            m.w_u8(top.wrapping_add(TI_MIP_NUM), mip_level);
            let mip_level = m.r_u8(pix_header.wrapping_add(PH_MIPMAP_LEVEL));
            // MIPTBP fields: page and buffer width of levels 1, 2 and 3.
            let field = match mip_level {
                1 => {
                    let first = m.r_u32(head.wrapping_add(HEAD_TEX_INFO));
                    let index = (tex_info.wrapping_sub(first) as i32) / TEX_INFO_SIZE as i32;
                    m.w_u16(top.wrapping_add(TI_MIP_OFS), index as u16);
                    Some(0)
                }
                2 => Some(20),
                3 => Some(40),
                _ => None,
            };
            if let Some(shift) = field {
                let width = m.r_u8(tex_info.wrapping_add(TI_WIDTH));
                let page = u64::from(m.r_u16(tex_info.wrapping_add(TI_PIX_ADR)));
                m.w_u64(
                    tex_info.wrapping_add(TI_TEX0),
                    (page << shift) | (buffer_width(width) << (shift + 14)),
                );
            }
        } else {
            let clut = u64::from(m.r_u16(tex_info.wrapping_add(TI_CLUT_ADR)));
            let tex0 = tex0_base(m, tex_info) | (clut << 37) | (0x2000_0000 << 32);
            m.w_u64(tex_info.wrapping_add(TI_TEX0), tex0);
        }

        page = page.wrapping_add(pages);
        if shares_page {
            m.w_u32(frame_info.wrapping_add(FI_PIX_ADR_S), page);
        } else {
            m.w_u32(frame_info.wrapping_add(FI_PIX_ADR), page);
        }
        pix_header = pix_header.wrapping_add(PIX_HEADER_SIZE);
        pix_num = pix_num.wrapping_sub(1);
    }

    if mode == 1 && m.r_u8(oim.wrapping_add(OH_TRANS_FLG)) != 0 {
        m.call(
            TEX_TRANS_SET_HEAD,
            &[sx(vram), sx(frame_info), sx(head)],
            &[],
        );
    }
    m.r_u32(head.wrapping_add(HEAD_TEX_INFO))
}
