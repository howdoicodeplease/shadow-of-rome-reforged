//! Hand port of `classSHADOW::shadowpanel_draw`, which the translator could
//! not draft.

use crate::guest::Guest;
use crate::rt::{self, sx, Mem};
use sor_ps2::Ps2F32;

const SCE_DMA_GET_CHAN: u32 = 0x101f08;
const SCE_DMA_SEND_N: u32 = 0x1022a0;
const SCE_DMA_SEND_I: u32 = 0x102318;
const SCE_DMA_SYNC: u32 = 0x1024d8;
const FLUSH_CACHE: u32 = 0x10ef60;
const SCE_VU0_SCALE_VECTOR: u32 = 0x103268;
/// `classVRAM::get_tex_handle(unsigned char, unsigned int)`.
const GET_TEX_HANDLE: u32 = 0x12f0a0;
/// `classTEX_HANDLE::get_tex0(unsigned int, unsigned int)`.
const GET_TEX0: u32 = 0x12ea90;
/// `Vu0_make_matrix_shadow(float (*)[4], float *, float *)`.
const VU0_MAKE_MATRIX_SHADOW: u32 = 0x132ec0;
/// `Vu0_rot_trans_pers_NClip_Zofs(int *, float *, float (*)[4], float *, int)`.
const VU0_ROT_TRANS_PERS_NCLIP_ZOFS: u32 = 0x132c60;
/// Queues a finished packet for drawing.
const DRAW_ENTRY: u32 = 0x149f30;

// Hardware registers.
const D8_SADR: u32 = 0x1000_d080;
const D9_SADR: u32 = 0x1000_d480;
const D_SQWC: u32 = 0x1000_e030;

// Globals.
/// The open DMA tag, VIF code and GIF tag of the packet being built.
const DMA_TAG_PTR: u32 = 0x4b1f5c;
const VIF_CODE_PTR: u32 = 0x4b1f60;
const GIF_TAG_PTR: u32 = 0x4b1f64;
/// Next free quadword of the packet buffer.
const PACKET_BUFFER_PTR: u32 = 0x4ecd3c;
const VRAM: u32 = 0x4ecd50;
const GSYS_REGS_PTR: u32 = 0x4ec27c;
const GSYS_ALPHA: u32 = 0x20;
const TEXSTQ_DATA: u32 = 0x484cf0;
const SCREEN_MATRIX: u32 = 0x4d38b0;
const DRAW_QUEUE: u32 = 0x4d3b70;
const UNCACHED: u32 = 0x2000_0000;
const PHYSICAL: u32 = 0x0fff_ffff;

// Scratchpad layout.
const SPR: u32 = 0x7000_0000;
const SPR_SHADOW_NORMAL: u32 = SPR | 0xc10;
const SPR_LIGHT_DIR: u32 = SPR | 0xc20;
const SPR_SHADOW_MATRIX: u32 = SPR | 0xc40;
const SPR_WORLD_POS: u32 = SPR | 0xca0;
const SPR_SHADOW_SCALE: u32 = SPR | 0xce0;
const SPR_SCREEN_POS: u32 = SPR | 0xd00;
const SPR_Q: u32 = SPR | 0xd40;
const SPR_SHADOW_HEIGHT: u32 = SPR | 0xe00;
const SPR_PACKET: u32 = SPR | 0xf00;
const SPR_ST: u32 = SPR | 0xf80;
const SPR_TEXSTQ: u32 = SPR | 0xfc0;

// classSHADOW
const SHADOW_MODEL_NUM: u32 = 0x2000;
const SHADOW_PANEL_DEF: u32 = 0x2004;
const DEF_TEX_KIND: u32 = 0x0;
const DEF_PIX_NO: u32 = 0x4;
const DEF_CLUT_NO: u32 = 0x5;
// SHADOW_MODEL_PANEL
const WORK_SHIFT: u32 = 6;
const WORK_TYPE: u32 = 0x0;
const WORK_MODEL: u32 = 0x4;
const WORK_LIGHT_DIR: u32 = 0x10;
const WORK_PLANE: u32 = 0x20;
const WORK_ALPHA: u32 = 0x34;
// classMODEL
const MODEL_JNT_NUM: u32 = 0x6a;
const MODEL_JNT_INFO: u32 = 0x70;
const MODEL_MOD: u32 = 0x78;
const MODEL_JNT: u32 = 0x80;
const MODEL_WMAT: u32 = 0x90;
const MOD_OBJ_INFO: u32 = 0x8;
const OBJ_SHADOW_PANEL_TBL: u32 = 0x20;
// MOD_SHADOWPANEL_TBL
const PANEL_ATTENUATION: u32 = 0x0;
const PANEL_EXPANSION: u32 = 0x4;
const PANEL_THICK: u32 = 0x8;
const PANEL_ALPHA: u32 = 0x48;
// _JNT_WK
const JNT_WK_SIZE: u32 = 0xe0;
const JNT_PARENT: u32 = 0xd5;

/// A VU0 vector register: x, y, z, w as raw bits.
type Vf = [u32; 4];

fn lane(v: Vf, i: usize) -> Ps2F32 {
    Ps2F32::from_bits(v[i])
}

fn load_vector(m: &mut Mem<'_>, addr: u32) -> Vf {
    rt::words(m.r_u128(addr))
}

fn store_vector(m: &mut Mem<'_>, addr: u32, v: Vf) {
    m.w_u128(addr, rt::pack(v));
}

fn lanewise(a: Vf, b: Vf, op: impl Fn(Ps2F32, Ps2F32) -> Ps2F32) -> Vf {
    [0, 1, 2, 3].map(|i| op(lane(a, i), lane(b, i)).to_bits())
}

fn scaled(a: Vf, k: Ps2F32) -> Vf {
    a.map(|x| (Ps2F32::from_bits(x) * k).to_bits())
}

fn float_from_u8(v: u8) -> Ps2F32 {
    Ps2F32::from_i32(i32::from(v))
}

/// `(unsigned int)x` as the compiler converts it.
fn float_to_u32(x: Ps2F32) -> u32 {
    let two_pow_31 = Ps2F32::from_bits(0x4f00_0000);
    if two_pow_31.ps2_le(x) {
        (x - two_pow_31).to_i32() as u32 | 0x8000_0000
    } else {
        x.to_i32() as u32
    }
}

fn clamp_unit(x: Ps2F32) -> Ps2F32 {
    let mut x = x;
    if !Ps2F32::ZERO.ps2_le(x) {
        x = Ps2F32::ZERO;
    }
    if Ps2F32::ONE.ps2_lt(x) {
        x = Ps2F32::ONE;
    }
    x
}

/// Quadwords from `from` up to `to`.
fn quadwords(to: u32, from: u32) -> u32 {
    ((to.wrapping_sub(from) as i32) / 16) as u32
}

/// Writes two 64-bit words at `*p` and moves on.
fn put(m: &mut Mem<'_>, p: &mut u32, lo: u64, hi: u64) {
    m.w_u64(*p, lo);
    m.w_u64(p.wrapping_add(8), hi);
    *p = p.wrapping_add(16);
}

fn gif_open(m: &mut Mem<'_>, p: &mut u32, tag: u64, regs: u64) {
    m.w_u64(*p, tag);
    m.w_u64(p.wrapping_add(8), regs);
    m.w_u32(GIF_TAG_PTR, *p);
    *p = p.wrapping_add(16);
}

/// Closes the open GIF tag with EOP set: NLOOP from the quadwords written
/// since. A tag with FLG 3 is left with NLOOP 0 (the original does not
/// set it at all; no tag opened here has that format).
fn gif_close(m: &mut Mem<'_>, end: u32) {
    let tag = m.r_u32(GIF_TAG_PTR);
    let word = m.r_u32(tag.wrapping_add(4));
    let format = (word >> 26) & 3;
    let nreg = (word >> 28) & 0xf;
    let nloop = match format {
        1 => rt::div_u32(quadwords(end, tag).wrapping_sub(1) << 1, nreg) as u16,
        0 | 2 => {
            let tag = m.r_u32(GIF_TAG_PTR);
            quadwords(end, tag).wrapping_sub(1) as u16
        }
        _ => 0,
    };
    let tag = m.r_u32(GIF_TAG_PTR);
    m.w_u16(tag, nloop | 0x8000);
}

fn dma_sync(m: &mut Mem<'_>, channel: u64) {
    let (chan, _) = m.call(SCE_DMA_GET_CHAN, &[channel], &[]);
    m.call(SCE_DMA_SYNC, &[chan, 0, 0], &[]);
}

/// `shadowpanel_draw__11classSHADOWFv` at `0x3c5dd0` (3360 bytes), decomp `c_shadow/3c5dd0_shadowpanel_draw.cpp`.
///
/// Draws the joint-panel shadows: for every panel-type shadow work the
/// model's joint positions are pulled into the scratchpad and flattened
/// onto the shadow plane, and each joint/parent pair becomes a textured
/// quad whose alpha fades with the height above the plane.
pub fn shadowpanel_draw_3c5dd0(g: &mut dyn Guest, p0: u32) {
    let m = &mut Mem::new(g);
    shadowpanel_draw(m, p0);
}

pub(super) fn run_3c5dd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    shadowpanel_draw(m, this);
    (0, Ps2F32::ZERO)
}

fn shadowpanel_draw(m: &mut Mem<'_>, this: u32) {
    let zofs = Ps2F32::from_bits(0xc240_0000); // -48.0
    let define = this.wrapping_add(SHADOW_PANEL_DEF);

    m.w_u32(D9_SADR, SPR_TEXSTQ & 0xffff);
    let (chan, _) = m.call(SCE_DMA_GET_CHAN, &[9], &[]);
    m.call(SCE_DMA_SEND_N, &[chan, sx(TEXSTQ_DATA), 4], &[]);
    m.call(FLUSH_CACHE, &[0], &[]);

    let buffer = m.r_u32(PACKET_BUFFER_PTR);
    let tag_begin = (buffer.wrapping_add(15) & !15) | UNCACHED;
    let mut tag_end = tag_begin;
    let tex_kind = m.r_u32(define.wrapping_add(DEF_TEX_KIND));
    let (texture, _) = m.call(GET_TEX_HANDLE, &[sx(VRAM), 0, sx(tex_kind)], &[]);
    if texture == 0 {
        return;
    }
    let clut_no = u64::from(m.r_u8(define.wrapping_add(DEF_CLUT_NO)));
    let pix_no = u64::from(m.r_u8(define.wrapping_add(DEF_PIX_NO)));
    let (tex0, _) = m.call(GET_TEX0, &[texture, pix_no, clut_no], &[]);

    // DMA tag, with the VIF code in its upper half.
    m.w_u32(tag_end, 0x1000_0000);
    m.w_u32(tag_end.wrapping_add(4), 0);
    m.w_u32(tag_end.wrapping_add(8), 0);
    m.w_u32(tag_end.wrapping_add(12), 0);
    m.w_u32(DMA_TAG_PTR, tag_end);
    m.w_u32(VIF_CODE_PTR, tag_end);
    tag_end = tag_end.wrapping_add(16);

    // Register settings: A+D packets.
    gif_open(m, &mut tag_end, 0x1000_0000_0000_0000, 0xe);
    put(m, &mut tag_end, 0x44, 0x42);
    put(m, &mut tag_end, 0, 0x8);
    put(m, &mut tag_end, 0x61, 0x14);
    put(m, &mut tag_end, 0x51001, 0x47);
    put(m, &mut tag_end, 0xff00_0000_0008_0000, 0x4c);
    put(m, &mut tag_end, 0x5c, 0);
    put(m, &mut tag_end, tex0, 0x6);
    gif_close(m, tag_end);

    // The quads: REGLIST of (RGBAQ, ST, XYZ2) x 4.
    gif_open(m, &mut tag_end, 0xc400_0000_0000_0000, 0);
    m.w_u64(tag_end.wrapping_sub(8), 0x5215_21d2_1d21);

    // The side vector keeps its w lane from one quad to the next.
    let mut side: Vf = [0; 4];

    let mut model: u32 = 0;
    while model < m.r_u32(this.wrapping_add(SHADOW_MODEL_NUM)) {
        m.step();
        let work = this.wrapping_add(model << WORK_SHIFT);
        model = model.wrapping_add(1);
        if m.r_u32(work.wrapping_add(WORK_TYPE)) != 1 {
            continue;
        }
        let model_ptr = m.r_u32(work.wrapping_add(WORK_MODEL));
        let mod_head = m.r_u32(model_ptr.wrapping_add(MODEL_MOD));
        let obj_info = m.r_u32(mod_head.wrapping_add(MOD_OBJ_INFO));
        if obj_info == 0 {
            continue;
        }
        let panel = m.r_u32(obj_info.wrapping_add(OBJ_SHADOW_PANEL_TBL));
        if panel == 0 {
            continue;
        }
        let joints = m.r_u32(model_ptr.wrapping_add(MODEL_JNT));
        let jnt_num = u32::from(m.r_u16(model_ptr.wrapping_add(MODEL_JNT_NUM)));

        // Joint world positions into the scratchpad, from its start.
        m.w_u32(D9_SADR, 0);
        m.w_u32(D_SQWC, 0x10003);
        let (chan, _) = m.call(SCE_DMA_GET_CHAN, &[9], &[]);
        let world_matrices = m.r_u32(model_ptr.wrapping_add(MODEL_WMAT));
        m.call(
            SCE_DMA_SEND_I,
            &[
                chan,
                sx(world_matrices.wrapping_add(0x30)),
                u64::from(jnt_num),
            ],
            &[],
        );

        let attenuation = m.r_f32(panel.wrapping_add(PANEL_ATTENUATION));
        let expansion = m.r_f32(panel.wrapping_add(PANEL_EXPANSION));
        let fade = Ps2F32::ONE / attenuation;
        let plane = m.r_u128(work.wrapping_add(WORK_PLANE));
        m.w_u128(SPR_SHADOW_NORMAL, plane);
        m.call(
            SCE_VU0_SCALE_VECTOR,
            &[sx(SPR_LIGHT_DIR), sx(work.wrapping_add(WORK_LIGHT_DIR))],
            &[Ps2F32::from_bits(0xbf80_0000)],
        );
        m.call(
            VU0_MAKE_MATRIX_SHADOW,
            &[
                sx(SPR_SHADOW_MATRIX),
                sx(work.wrapping_add(WORK_PLANE)),
                sx(SPR_LIGHT_DIR),
            ],
            &[],
        );
        let shadow_matrix: [Vf; 4] =
            [0, 1, 2, 3].map(|row| load_vector(m, SPR_SHADOW_MATRIX + 16 * row));
        dma_sync(m, 9);

        // Flatten every joint onto the plane and keep how far it moved in y.
        // The original counts down from the joint count without testing
        // it first.
        let mut remaining = jnt_num;
        let mut position = SPR;
        let mut height = SPR_SHADOW_HEIGHT;
        loop {
            m.step();
            let joint = load_vector(m, position);
            let y = m.r_f32(position.wrapping_add(4));
            let mut acc = [0, 1, 2, 3].map(|l| lane(shadow_matrix[0], l) * lane(joint, 0));
            acc = [0, 1, 2, 3].map(|l| lane(shadow_matrix[1], l).mul_add(lane(joint, 1), acc[l]));
            acc = [0, 1, 2, 3].map(|l| lane(shadow_matrix[2], l).mul_add(lane(joint, 2), acc[l]));
            let flat: Vf = [0, 1, 2, 3].map(|l| {
                lane(shadow_matrix[3], l)
                    .mul_add(lane(joint, 3), acc[l])
                    .to_bits()
            });
            remaining = remaining.wrapping_sub(1);
            store_vector(m, position, flat);
            let flat_y = m.r_f32(position.wrapping_add(4));
            m.w_f32(height, y - flat_y);
            position = position.wrapping_add(16);
            height = height.wrapping_add(4);
            if remaining == 0 {
                break;
            }
        }

        let mut jnt: u32 = 1;
        while jnt < jnt_num {
            m.step();
            let this_jnt = jnt;
            jnt += 1;
            let thick_byte = m.r_u8(panel.wrapping_add(this_jnt).wrapping_add(PANEL_THICK));
            let joint_wk = joints.wrapping_add(this_jnt * JNT_WK_SIZE);
            let parent = u32::from(m.r_u8(joint_wk.wrapping_add(JNT_PARENT)));
            let thick = float_from_u8(thick_byte);
            if Ps2F32::ZERO.ps2_eq(thick) {
                continue;
            }
            if m.r_u8(panel.wrapping_add(this_jnt).wrapping_add(PANEL_ALPHA)) == 0
                && m.r_u8(panel.wrapping_add(parent).wrapping_add(PANEL_ALPHA)) != 0
            {
                continue;
            }
            let jnt_info_tbl = m.r_u32(model_ptr.wrapping_add(MODEL_JNT_INFO));
            let jnt_info = m.r_u8(jnt_info_tbl.wrapping_add(this_jnt));
            if jnt_info == 2 || jnt_info == 8 {
                continue;
            }
            if m.r_u8(joint_wk.wrapping_add(JNT_PARENT)) == 0xff {
                continue;
            }
            let height_here = m.r_f32(SPR_SHADOW_HEIGHT.wrapping_add(this_jnt << 2));
            let height_parent = m.r_f32(SPR_SHADOW_HEIGHT.wrapping_add(parent << 2));
            let mut alpha_here = clamp_unit(fade * (attenuation - height_here));
            let mut alpha_parent = clamp_unit(fade * (attenuation - height_parent));
            if Ps2F32::ZERO.ps2_eq(alpha_here) && Ps2F32::ZERO.ps2_eq(alpha_parent) {
                continue;
            }

            // The quad around the bone, widened along the plane.
            let half_width = thick + expansion * (Ps2F32::ONE - alpha_here);
            m.w_f32(SPR_SHADOW_SCALE, half_width);
            let from = load_vector(m, SPR.wrapping_add(parent << 4));
            let to = load_vector(m, SPR.wrapping_add(this_jnt << 4));
            let normal = load_vector(m, SPR_SHADOW_NORMAL);
            let mut along = lanewise(to, from, |a, b| a - b);
            let width = lane(load_vector(m, SPR_SHADOW_SCALE), 0);
            // side = along x normal
            let cross_acc = [
                lane(along, 1) * lane(normal, 2),
                lane(along, 2) * lane(normal, 0),
                lane(along, 0) * lane(normal, 1),
            ];
            side[0] = lane(normal, 1)
                .mul_sub(lane(along, 2), cross_acc[0])
                .to_bits();
            side[1] = lane(normal, 2)
                .mul_sub(lane(along, 0), cross_acc[1])
                .to_bits();
            side[2] = lane(normal, 0)
                .mul_sub(lane(along, 1), cross_acc[2])
                .to_bits();
            let length_squared = {
                let zz = lane(along, 2) * lane(along, 2);
                let yy_zz = lane(along, 1).mul_add(lane(along, 1), zz);
                lane(along, 0).mul_add(lane(along, 0), yy_zz)
            };
            along = scaled(along, width);
            side = scaled(side, width);
            let inverse_length = Ps2F32::ONE.rsqrt(length_squared);
            along = scaled(along, inverse_length);
            side = scaled(side, inverse_length);
            let near = lanewise(from, along, |a, b| a - b);
            let far = lanewise(to, along, |a, b| a + b);
            let corners = [
                lanewise(near, side, |a, b| a - b),
                lanewise(near, side, |a, b| a + b),
                lanewise(far, side, |a, b| a - b),
                lanewise(far, side, |a, b| a + b),
            ];
            for (i, corner) in corners.into_iter().enumerate() {
                store_vector(m, SPR_WORLD_POS + 16 * i as u32, corner);
            }

            let mut visible = u64::MAX;
            for i in 0..4u32 {
                let (drawn, _) = m.call(
                    VU0_ROT_TRANS_PERS_NCLIP_ZOFS,
                    &[
                        sx(SPR_SCREEN_POS + 16 * i),
                        sx(SPR_WORLD_POS + 16 * i),
                        sx(SCREEN_MATRIX),
                        sx(SPR_Q + 4 * i),
                        sx(zofs.to_i32() as u32),
                    ],
                    &[],
                );
                visible &= drawn;
            }
            if visible == 0 {
                continue;
            }

            let one_128th = Ps2F32::from_bits(0x3c00_0000);
            let panel_alpha = m.r_u8(panel.wrapping_add(this_jnt).wrapping_add(PANEL_ALPHA));
            alpha_here = alpha_here * (one_128th * float_from_u8(panel_alpha));
            let panel_alpha = m.r_u8(panel.wrapping_add(parent).wrapping_add(PANEL_ALPHA));
            alpha_parent = alpha_parent * (one_128th * float_from_u8(panel_alpha));
            let work_alpha = float_from_u8(m.r_u8(work.wrapping_add(WORK_ALPHA)));
            let colour_here = (float_to_u32(work_alpha * alpha_here) & 0xff) << 24;
            let work_alpha = float_from_u8(m.r_u8(work.wrapping_add(WORK_ALPHA)));
            let colour_parent = (float_to_u32(work_alpha * alpha_parent) & 0xff) << 24;

            // Texture coordinates of the four corners, each times its q.
            let q = load_vector(m, SPR_Q);
            for i in 0..4u32 {
                let stq = load_vector(m, SPR_TEXSTQ + 16 * i);
                store_vector(m, SPR_ST + 16 * i, scaled(stq, lane(q, i as usize)));
            }
            dma_sync(m, 8);

            let colours = [colour_here, colour_here, colour_parent, colour_parent];
            for (i, colour) in colours.into_iter().enumerate() {
                let vertex = SPR_PACKET + 0x18 * i as u32;
                let st = SPR_ST + 16 * i as u32;
                let screen = SPR_SCREEN_POS + 16 * i as u32;
                m.w_u32(vertex, colour);
                let q = m.r_u32(st + 8);
                m.w_u32(vertex + 0x4, q);
                let s = m.r_u32(st);
                m.w_u32(vertex + 0x8, s);
                let t = m.r_u32(st + 4);
                m.w_u32(vertex + 0xc, t);
                let x = m.r_u32(screen);
                m.w_u16(vertex + 0x10, x as u16);
                let y = m.r_u32(screen + 4);
                m.w_u16(vertex + 0x12, y as u16);
                let z = m.r_u32(screen + 8);
                m.w_u32(vertex + 0x14, z);
            }
            m.w_u32(D8_SADR, SPR_PACKET & 0xffff);
            let (chan, _) = m.call(SCE_DMA_GET_CHAN, &[8], &[]);
            m.call(
                SCE_DMA_SEND_N,
                &[chan, u64::from(tag_end & PHYSICAL), 6],
                &[],
            );
            tag_end = tag_end.wrapping_add(0x60);
        }
    }
    gif_close(m, tag_end);

    // Restore the alpha registers.
    gif_open(m, &mut tag_end, 0x1000_0000_0000_0000, 0xe);
    put(m, &mut tag_end, 0x517fd, 0x47);
    let gs_regs = m.r_u32(GSYS_REGS_PTR);
    let alpha = m.r_u64(gs_regs.wrapping_add(GSYS_ALPHA));
    put(m, &mut tag_end, alpha, 0x4c);
    gif_close(m, tag_end);

    let vif_code = m.r_u32(VIF_CODE_PTR);
    let direct = quadwords(tag_end, vif_code).wrapping_sub(1) | 0x5000_0000;
    let vif_code = m.r_u32(VIF_CODE_PTR);
    m.w_u32(vif_code.wrapping_add(12), direct);

    let dma_tag = m.r_u32(DMA_TAG_PTR);
    let qwc = quadwords(tag_end, dma_tag).wrapping_sub(1);
    let dma_tag = m.r_u32(DMA_TAG_PTR);
    m.w_u16(dma_tag, qwc as u16);

    // End tag.
    let last = tag_end;
    m.w_u32(tag_end, 0x7000_0000);
    m.w_u32(tag_end.wrapping_add(4), 0);
    m.w_u32(tag_end.wrapping_add(8), 0);
    m.w_u32(tag_end.wrapping_add(12), 0);
    m.w_u32(DMA_TAG_PTR, tag_end);
    tag_end = tag_end.wrapping_add(16);
    m.w_u32(PACKET_BUFFER_PTR, tag_end & PHYSICAL);
    m.call(
        DRAW_ENTRY,
        &[
            sx(DRAW_QUEUE),
            u64::from(tag_begin & PHYSICAL),
            u64::from(last & PHYSICAL),
            5,
        ],
        &[],
    );
    dma_sync(m, 8);
}
