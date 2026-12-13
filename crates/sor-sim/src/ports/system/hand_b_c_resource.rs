//! Hand port of `classRESOURCE::resource_set_core`, which the translator
//! could not draft.

use super::vl_b::{call, call32, positive};
use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

// ---- FILE_LINK_INFO ----
const INFO_LINK_TYPE: u32 = 0x0;
const INFO_GROUP: u32 = 0x1;
const INFO_ID: u32 = 0x2;
const INFO_TYPE: u32 = 0x3;
const INFO_SIZE: u32 = 0x8;
const INFO_CUSTOM32: u32 = 0xc;

// ---- classRESOURCE ----
const RES_BG_TEX_HANDLE: u32 = 0x0;
const RES_AREA_PROG: u32 = 0x8;
const RES_EVSCR_DATA: u32 = 0x24;
const RES_EVSCR_DATA_CNT: u32 = 0x44;
const RES_CAMERA_DATA: u32 = 0x48;
const RES_CAMERA_DATA_CNT: u32 = 0xc8;
const RES_EVCAM_DATA: u32 = 0xcc;
const RES_EVCAM_DATA_CNT: u32 = 0x16c;
const RES_STREAM_DATA: u32 = 0x170;
const RES_STREAM_DATA_CNT: u32 = 0x180;
const RES_FACIAL_DATA: u32 = 0x184;
const RES_FACIAL_DATA_CNT: u32 = 0x244;
const RES_EFFECT_DATA: u32 = 0x248;
const RES_EFFECT_DATA_CNT: u32 = 0x308;
const RES_EFC_OVL_DATA: u32 = 0x30c;
const RES_EFC_OVL_TYPE: u32 = 0x314;
const RES_EFC_OVL_DATA_CNT: u32 = 0x318;
/// `sizeof(RESOURCE_INFO)` and its fields.
const RESOURCE_INFO_SIZE: u32 = 12;
const RI_GROUP: u32 = 0x1;
const RI_ID: u32 = 0x2;
const RI_TYPE: u32 = 0x3;
const RI_RES: u32 = 0x4;
const RI_SIZE: u32 = 0x8;

// ---- globals ----
const AREA_PROG_TBL: u32 = 0x0042_7660;
const AREA_NO: u32 = 0x004b_e2e8;
const FACIAL_ID: u32 = 0x004b_e338;
const EFC_DATA_PTR: u32 = 0x004b_1f54;
const AREA_PROG_LOAD: u32 = 0x006b_0000;
const TV_MODE: u32 = 0x0055_1402;
const LANGUAGE: u32 = 0x0055_1404;
const VRAM_LOAD_FLAG: u32 = 0x004e_a168;
const SUBTASK_BUF: u32 = 0x0055_10f4;
const DAT_0055583C: u32 = 0x0055_583c;
const DAT_00555964: u32 = 0x0055_5964;
const SAVELOAD_BUF: u32 = 0x0055_85cc;
const SAVELOAD_BUF_TBL: u32 = 0x0055_85d4;
const SAVELOAD_BUF_CNT: u32 = 0x0055_85dc;
const SUB_BUF_C: u32 = 0x0055_57f4;
const SUB_BUF_C_BASE: u32 = 0x00b3_0000;
const SUB_BUF_D: u32 = 0x0056_8814;
const SUB_BUF_10: u32 = 0x0056_a2e4;
const LIGHT_DATA: u32 = 0x0050_4804;
const ANM_SPR_A: u32 = 0x0055_5814;
const ANM_SPR_C: u32 = 0x0055_57e0;
const ANM_SPR_0: u32 = 0x0055_5810;
const ANM_SPR_5: u32 = 0x0055_5988;
const ANM_SPR_12: u32 = 0x0055_598c;
const ANM_SPR_7: u32 = 0x0055_5628;
const ANM_SPR_E: u32 = 0x0056_8d78;
const ANM_SPR_10: u32 = 0x0056_a2e8;
const ANM_SPR_F: u32 = 0x0056_931c;
const ANM_SPR_TITLE: u32 = 0x004f_0830;
const FMT_LINK_9A: u32 = 0x0049_8c60;
const FMT_LINK_97: u32 = 0x0049_8c90;
/// Timer 0's counter.
const RCNT0_COUNT: u32 = 0x1000_0000;

// ---- objects ----
const MESSAGE: u32 = 0x004f_0830;
const VRAM: u32 = 0x004e_cd50;
const HEAP: u32 = 0x004b_d6c0;
const SYSTEM: u32 = 0x004e_a140;
const ADJ_SCR_MAN: u32 = 0x004c_8a60;
const ADJ_SCR_MAN2: u32 = 0x004c_8ad0;
const ACT_ATR: u32 = 0x004e_8080;
const WORLD_MAP: u32 = 0x0052_6f20;
const SUB_TASK: u32 = 0x0055_0140;
const NOISE_SPOT_MAN: u32 = 0x0050_3af0;
const SND_OBST_MAN: u32 = 0x0050_3b00;
const SCREFC: u32 = 0x0054_7280;
const LIGHT: u32 = 0x0050_3b80;
const OM_COLOR: u32 = 0x0055_1110;
const EFC_COLOR: u32 = 0x0056_8f50;
const WATER_CTRL: u32 = 0x0055_f7d0;
const IK_AREA: u32 = 0x004b_1f40;
const RACE_ROUTE: u32 = 0x0054_5210;
const ITEM: u32 = 0x004b_da00;
const ENEMY_PLOT: u32 = 0x0055_6a10;
const WEAPON_MAN: u32 = 0x0055_58d0;
const COCKPIT_DATA: u32 = 0x004f_f658;
const COCKPIT: u32 = 0x004f_f610;
const EM_CTRLCODE_MAN: u32 = 0x0052_3bd0;
const POS_INFO_MAN: u32 = 0x004b_1d70;
const MESS_SEQ: u32 = 0x004f_57d0;
const MIMESEQ_MAN: u32 = 0x004b_1e38;
const MDR_MAN: u32 = 0x004b_1bf8;
const SAVELOAD: u32 = 0x0055_8580;
const ANM_OBJ: u32 = 0x0055_0148;
const BIOGRAPHY: u32 = 0x0056_7860;
const ANM_OBJ2: u32 = 0x0056_9338;
const PALSELECT_TASK: u32 = 0x0055_8460;
const TITLE_TASK: u32 = 0x004c_4570;
const EFF_ANIM: u32 = 0x0056_8840;
const SHOP: u32 = 0x0055_5920;
const BRIEFING_MEMO: u32 = 0x0055_e800;
const BRIEFING_TASK: u32 = 0x0055_8550;
const STORY_TASK: u32 = 0x0055_d7f0;
const RESULT_TASK: u32 = 0x0056_76e0;
const COMPLETE_DEMO: u32 = 0x0055_59f0;

// ---- classGAME_TASK Game ----
const GAME_SCR_NUM: u32 = 0x004c_45b9;
const GAME_SW: u32 = 0x004c_45c0;
const SCR_SIZE: u32 = 0x2220;
const SCR_MODEL: u32 = 0x10;
const SCR_OT_LV: u32 = 0x2214;
const MODEL_SCR_SIZE: u32 = 0x1e0;
const MODEL_VTABLE: u32 = 0x1b0;
const MODEL_TEX_BUF: u32 = 0x130;
const VT_MODEL_BASE: u32 = 0x004b_0940;
const VT_MODEL_SCR: u32 = 0x004b_0960;

// ---- classSNDSYS Snd ----
const SND: u32 = 0x0050_4cc0;
const SND_SLOT_SIZE: u32 = 0x48;
const SND_SLOT_ID: u32 = 0x1d;
const SND_SLOT_TYPE: u32 = 0x1e;
const SND_SLOTS: u32 = 48;
const SND_PLAYER_ID: u32 = SND + 0x3205;
const SND_INIT_FLAG: u32 = SND + 0x3208;
const SND_PAL50_LOAD: u32 = SND + 0x320a;

// ---- callees ----
const FN_MEMCPY: u32 = 0x125ba0;
const FN_PRINTF: u32 = 0x126f60;
const FN_HEAP_MALLOC: u32 = 0x12c6c0;
const FN_VRAM_GET_TEX_HANDLE: u32 = 0x12f0a0;
const FN_VRAM_ALLOC: u32 = 0x12f1d0;
const FN_RES_MAN_ENTRY: u32 = 0x13ad30;
const FN_RESOURCE_SET_MAIN: u32 = 0x13af70;
const FN_SET_VRAM: u32 = 0x13b120;
const FN_TITLE_DATA_SET_HEAP2: u32 = 0x140440;
const FN_TITLE_DATA_SET_HEAP: u32 = 0x140500;
const FN_NEW_MODEL_ENTRY: u32 = 0x1461c0;
const FN_MDR_SEARCH: u32 = 0x158660;
const FN_ACT_ATR_DATA_SET: u32 = 0x1d8680;
const FN_SYSTEM_WORK_MALLOC: u32 = 0x1e8ef0;
const FN_ANIME_CHARIOT_MOJI: u32 = 0x208d00;
const FN_ANIME_SALVO: u32 = 0x208e00;
const FN_ANIME_BOSS: u32 = 0x208ed0;
const FN_ANIME_CHARIOT: u32 = 0x208fd0;
const FN_ANIME_ITEM: u32 = 0x2090d0;
const FN_ANIME_MOJI: u32 = 0x2091a0;
const FN_ANIME_DATA_SET: u32 = 0x209270;
const FN_OBSTRUCT_ENTRY: u32 = 0x2129f0;
const FN_MESSAGE_SET_DATA: u32 = 0x218f60;
const FN_MODEL_SCR_INIT: u32 = 0x223a50;
const FN_LIGHT_SET_DATA: u32 = 0x226700;
const FN_PLACEMENT_NEW: u32 = 0x226b20;
const FN_SET_VOLUME_CURV: u32 = 0x226e40;
const FN_DATA_DIVIDE_MOVE: u32 = 0x229400;
const FN_ROUTE_SE_SET: u32 = 0x22c770;
const FN_DATA_DIVIDE_SET: u32 = 0x22c890;
const FN_CODE_ENTRY: u32 = 0x26b250;
const FN_LOCAL_MAP_ENTRY: u32 = 0x28b8d0;
const FN_MAP_ENTRY: u32 = 0x28bcc0;
const FN_POS_INFO_ENTRY: u32 = 0x2a7600;
const FN_RACE_ROUTE_ENTRY: u32 = 0x2b1480;
const FN_SCREFC_SET_DATA: u32 = 0x2e5940;
const FN_SUB_TASK_DATA_LOAD: u32 = 0x2ee600;
const FN_OM_COLOR_DATA_SET: u32 = 0x2ef6c0;
const FN_WEP_BREAK_AREA_ENTRY: u32 = 0x308100;
const FN_SEQ_ENTRY: u32 = 0x308af0;
const FN_SHOP_DATA_SET: u32 = 0x30b900;
const FN_COMPLETE_DEMO_DATA_SET: u32 = 0x311a80;
const FN_INDICATE_AREA_ENTRY: u32 = 0x317560;
const FN_ROUND_COURSE_ENTRY: u32 = 0x317700;
const FN_ENTRY_CLO: u32 = 0x31c720;
const FN_PALSELECT_DATA_SET_HEAP: u32 = 0x32be70;
const FN_TEX_DATA_SET: u32 = 0x335950;
const FN_ANM_DATA_SET: u32 = 0x335970;
const FN_BRIEFING_TASK_DATA_SET: u32 = 0x336ae0;
const FN_ICON_ADR_SET: u32 = 0x33f330;
const FN_STORY_TASK_DATA_SET: u32 = 0x348df0;
const FN_BRIEFING_MEMO_DATA_SET: u32 = 0x350d90;
const FN_WATER_CTRL_SET_DATA: u32 = 0x361850;
const FN_IK_AREA_SET: u32 = 0x39f4e0;
const FN_RESULT_TASK_DATA_SET: u32 = 0x3ddb90;
const FN_EFFANIM_LOAD: u32 = 0x3e5340;
const FN_EFC_COLOR_DATA_SET: u32 = 0x3f73f0;

/// `resource_set_core__13classRESOURCEFPUcP14FILE_LINK_INFO` at `0x138ca0` (7976 bytes), decomp `c_resource/138ca0_resource_set_core.cpp`.
///
/// Hands one linked file to the subsystem its `Link_type` names. Returns
/// the buffer position after the data the subsystem keeps in place.
pub fn resource_set_core_138ca0(g: &mut dyn Guest, p0: u32, p1: u32, p2: u32) -> u8 {
    let r = run_138ca0(g, &[sx(p0), sx(p1), sx(p2)], &[]);
    r.0 as u8
}

pub(super) fn run_138ca0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let arg = |i: usize| int.get(i).copied().unwrap_or(0) as u32;
    let buf = resource_set_core(m, arg(0), arg(1), arg(2));
    (sx(buf), Ps2F32::ZERO)
}

/// The file's `Size`.
fn size(m: &mut Mem<'_>, info: u32) -> u32 {
    m.r_u32(info + INFO_SIZE)
}

/// `Group + ((Type << 16) + (Id << 8))`: the key textures are filed under.
fn tex_key(m: &mut Mem<'_>, info: u32) -> u32 {
    let ty = u32::from(m.r_u8(info + INFO_TYPE));
    let id = u32::from(m.r_u8(info + INFO_ID));
    let group = u32::from(m.r_u8(info + INFO_GROUP));
    group + ((ty << 16) + (id << 8))
}

/// Whether the file is for the language in use.
fn is_language(m: &mut Mem<'_>, info: u32) -> bool {
    m.r_u8(info + INFO_TYPE) == m.r_u8(LANGUAGE)
}

/// Sets bits in the VRAM load flags.
fn vram_flag(m: &mut Mem<'_>, bits: u32) {
    let v = m.r_u32(VRAM_LOAD_FLAG);
    m.w_u32(VRAM_LOAD_FLAG, v | bits);
}

/// Appends `buf` to the pointer list at `this + list` counted at
/// `this + cnt`.
fn push_ptr(m: &mut Mem<'_>, this: u32, list: u32, cnt: u32, buf: u32) {
    let n = m.r_u32(this.wrapping_add(cnt));
    m.w_u32(this.wrapping_add(cnt), n.wrapping_add(1));
    m.w_u32((n << 2).wrapping_add(this).wrapping_add(list), buf);
}

/// Appends an effect overlay of the given type.
fn push_efc_ovl(m: &mut Mem<'_>, this: u32, buf: u32, ty: u8) {
    let n = m.r_u32(this.wrapping_add(RES_EFC_OVL_DATA_CNT));
    m.w_u8(n.wrapping_add(this).wrapping_add(RES_EFC_OVL_TYPE), ty);
    push_ptr(m, this, RES_EFC_OVL_DATA, RES_EFC_OVL_DATA_CNT, buf);
}

/// The PAL50 sound bank bit of a sound file, if it is one of those banks.
fn pal50_bit(m: &mut Mem<'_>, info: u32) -> Option<u16> {
    let ty = m.r_u8(info + INFO_TYPE);
    match (m.r_u8(info + INFO_ID), ty) {
        (6, 16) => Some(0x1),
        (6, 192) => Some(0x2),
        (6, 216) => Some(0x4),
        (11, 83) => Some(0x8),
        (11, 85) => Some(0x10),
        (11, 86) => Some(0x20),
        (11, 176) => Some(0x40),
        (12, 82) => Some(0x80),
        _ => None,
    }
}

/// Hands a sound file to the sound driver and pumps the transfer, waiting
/// twelve timer ticks after each step that made progress.
fn snd_load(m: &mut Mem<'_>, info: u32, buf: u32) {
    call(m, FN_DATA_DIVIDE_SET, &[SND, info, buf, 0]);
    loop {
        let ret = call(m, FN_DATA_DIVIDE_MOVE, &[SND]);
        if ret == 0 {
            break;
        }
        if positive(ret) {
            let mut ticks = 12;
            let mut last = m.r_u32(RCNT0_COUNT);
            while ticks != 0 {
                m.step();
                let now = m.r_u32(RCNT0_COUNT);
                if last != now {
                    last = now;
                    ticks -= 1;
                }
            }
        }
        m.step();
    }
}

/// Copies the file to the sub screen buffer `*slot`, registers it with
/// `spr` and moves the buffer on.
fn sub_anm_data_set(m: &mut Mem<'_>, info: u32, buf: u32, slot: u32, spr: u32) {
    let res = m.r_u32(slot);
    let n = size(m, info);
    call(m, FN_MEMCPY, &[res, buf, n]);
    call(m, FN_ANM_DATA_SET, &[spr, res]);
    let n = size(m, info);
    m.w_u32(slot, res.wrapping_add(n));
}

fn resource_set_core(m: &mut Mem<'_>, this: u32, mut buf: u32, info: u32) -> u32 {
    let link_type = m.r_u8(info + INFO_LINK_TYPE);
    match link_type {
        3 => {
            let n = size(m, info);
            call(m, FN_MEMCPY, &[AREA_PROG_LOAD, buf, n]);
            m.w_u32(this.wrapping_add(RES_AREA_PROG), 0);
            let area = m.r_u16(AREA_NO);
            let mut entry = AREA_PROG_TBL;
            while m.r_i16(entry) >= 0 {
                m.step();
                if i32::from(area) == i32::from(m.r_i16(entry)) {
                    let func = m.r_u32(entry + 4);
                    m.w_u32(this.wrapping_add(RES_AREA_PROG), func);
                    break;
                }
                entry += 8;
            }
        }
        143 => {
            let ty = m.r_u8(info + INFO_TYPE);
            if ty == 0 || ty == m.r_u8(LANGUAGE) {
                let id = u32::from(m.r_u8(info + INFO_ID));
                let n = size(m, info);
                buf = call32(m, FN_MESSAGE_SET_DATA, &[MESSAGE, buf, n, id]);
            }
        }
        21 | 23 => {
            let handle = call32(m, FN_SET_VRAM, &[this, buf, 3, 32]);
            m.w_u32(this.wrapping_add(RES_BG_TEX_HANDLE), handle);
        }
        22 => {
            let entered = call(
                m,
                FN_RES_MAN_ENTRY,
                &[this, 9, u32::from(link_type), 32, 1, 0],
            );
            if positive(entered) {
                vram_flag(m, 0x80000);
                let handle = call32(m, FN_VRAM_ALLOC, &[VRAM, buf, 5, 288, 1]);
                m.w_u32(this.wrapping_add(RES_BG_TEX_HANDLE + 4), handle);
                buf = buf.wrapping_add(size(m, info));
            }
        }
        24 => {
            let scr = u32::from(m.r_u8(GAME_SCR_NUM));
            let sw = GAME_SW + scr * SCR_SIZE;
            let model = call32(m, FN_PLACEMENT_NEW, &[MODEL_SCR_SIZE, sw + SCR_MODEL]);
            if model != 0 {
                // The base class constructor, then the derived one.
                m.w_u32(model.wrapping_add(MODEL_VTABLE), VT_MODEL_BASE);
                m.w_u32(model.wrapping_add(MODEL_VTABLE), VT_MODEL_SCR);
            }
            m.w_u32(sw, model);
            let n = size(m, info);
            let scr = u32::from(m.r_u8(GAME_SCR_NUM));
            let model = m.r_u32(sw);
            let handle = m.r_u32(this.wrapping_add(RES_BG_TEX_HANDLE + (scr << 2)));
            buf = call32(
                m,
                FN_MODEL_SCR_INIT,
                &[model, buf, handle, buf.wrapping_add(n), 0],
            );
            let scr = u32::from(m.r_u8(GAME_SCR_NUM));
            m.w_u32(sw + SCR_OT_LV, scr + 2);
            let scr = m.r_u8(GAME_SCR_NUM);
            m.w_u8(GAME_SCR_NUM, scr.wrapping_add(1));
        }
        25 => {
            push_ptr(m, this, RES_CAMERA_DATA, RES_CAMERA_DATA_CNT, buf);
            buf = buf.wrapping_add(size(m, info));
        }
        27 => {
            call(m, FN_NEW_MODEL_ENTRY, &[ADJ_SCR_MAN, buf]);
        }
        29 => {
            let n = size(m, info);
            call(m, FN_MEMCPY, &[buf.wrapping_add(n), buf, n]);
            let n = size(m, info);
            call(m, FN_ACT_ATR_DATA_SET, &[ACT_ATR, buf, n]);
            let n = size(m, info);
            buf = buf.wrapping_add(n).wrapping_add(n);
        }
        30 => {
            call(m, FN_NEW_MODEL_ENTRY, &[ADJ_SCR_MAN2, buf]);
        }
        31 => {
            call(m, FN_MAP_ENTRY, &[WORLD_MAP, buf]);
        }
        152 => {
            let group = u32::from(m.r_u8(info + INFO_GROUP));
            if group == 35 && m.r_u8(info + INFO_ID) == 2 {
                if !is_language(m, info) {
                    return buf;
                }
                let entered = call(
                    m,
                    FN_RES_MAN_ENTRY,
                    &[this, 12, u32::from(link_type), group, 2, 0],
                );
                if positive(entered) {
                    let id = u32::from(m.r_u8(info + INFO_ID));
                    let group = u32::from(m.r_u8(info + INFO_GROUP));
                    call(m, FN_VRAM_ALLOC, &[VRAM, buf, 8, (id << 8) + group, 1]);
                    if m.r_u32(SUBTASK_BUF) == 0 {
                        let n = size(m, info);
                        let work = call32(m, FN_SYSTEM_WORK_MALLOC, &[SYSTEM, n, 128]);
                        m.w_u32(SUBTASK_BUF, work);
                        let work = m.r_u32(SUBTASK_BUF);
                        if work != 0 {
                            let n = size(m, info);
                            call(m, FN_MEMCPY, &[work, buf, n]);
                        }
                        call(m, FN_SUB_TASK_DATA_LOAD, &[SUB_TASK]);
                        buf = buf.wrapping_add(size(m, info));
                    }
                }
            } else {
                let id = u32::from(m.r_u8(info + INFO_ID));
                let ty = u32::from(m.r_u8(info + INFO_TYPE));
                let entered = call(
                    m,
                    FN_RES_MAN_ENTRY,
                    &[this, 12, u32::from(link_type), group, id, ty],
                );
                if positive(entered) {
                    let key = tex_key(m, info);
                    call(m, FN_VRAM_ALLOC, &[VRAM, buf, 8, key, 1]);
                    buf = buf.wrapping_add(size(m, info));
                }
            }
        }
        44 => {
            m.w_u32(EFC_DATA_PTR, buf);
            buf = buf.wrapping_add(size(m, info));
        }
        45 => {
            call(m, FN_OBSTRUCT_ENTRY, &[NOISE_SPOT_MAN, buf]);
        }
        52 => {
            call(m, FN_OBSTRUCT_ENTRY, &[SND_OBST_MAN, buf]);
        }
        145 => match m.r_u8(info + INFO_ID) {
            0 => {
                if m.r_u32(DAT_0055583C) == 0 {
                    m.w_u32(DAT_0055583C, buf);
                    buf = buf.wrapping_add(size(m, info));
                }
            }
            3 => {
                if m.r_u32(DAT_00555964) == 0 {
                    m.w_u32(DAT_00555964, buf);
                    buf = buf.wrapping_add(size(m, info));
                }
            }
            11 => {
                let res = m.r_u32(SAVELOAD_BUF);
                let n = size(m, info);
                call(m, FN_MEMCPY, &[res, buf, n]);
                let slot = m.r_u8(SAVELOAD_BUF_CNT);
                m.w_u8(SAVELOAD_BUF_CNT, slot.wrapping_add(1));
                m.w_u32(SAVELOAD_BUF_TBL + (u32::from(slot) << 2), res);
                let n = size(m, info);
                m.w_u32(SAVELOAD_BUF, res.wrapping_add(n.wrapping_add(15) & !15));
            }
            12 => {
                let n = size(m, info);
                call(m, FN_MEMCPY, &[SUB_BUF_C_BASE, buf, n]);
                vram_flag(m, 0x8000);
                call(m, FN_VRAM_ALLOC, &[VRAM, SUB_BUF_C_BASE, 9, 3107, 1]);
                let n = size(m, info);
                m.w_u32(SUB_BUF_C, n.wrapping_add(SUB_BUF_C_BASE));
            }
            13 => {
                let res = m.r_u32(SUB_BUF_D);
                let n = size(m, info);
                call(m, FN_MEMCPY, &[res, buf, n]);
                if res != 0 {
                    vram_flag(m, 0x8000);
                    call(m, FN_VRAM_ALLOC, &[VRAM, res, 9, 3363, 1]);
                }
                let n = size(m, info);
                m.w_u32(SUB_BUF_D, res.wrapping_add(n));
            }
            16 | 17 => {
                let res = m.r_u32(SUB_BUF_10);
                let n = size(m, info);
                call(m, FN_MEMCPY, &[res, buf, n]);
                let id = u32::from(m.r_u8(info + INFO_ID));
                let ty = u32::from(m.r_u8(info + INFO_TYPE));
                if res != 0 {
                    // subscreen_data_load
                    let key = (ty << 16) + (id << 8) + 35;
                    match id {
                        11 | 12 | 13 | 16 | 17 => {
                            vram_flag(m, 0x8000);
                            call(m, FN_VRAM_ALLOC, &[VRAM, res, 9, key, 1]);
                        }
                        0 | 2 | 3 | 6 => {
                            vram_flag(m, 0x10000);
                            call(m, FN_VRAM_ALLOC, &[VRAM, res, 8, key, 1]);
                        }
                        _ => {}
                    }
                }
                let n = size(m, info);
                m.w_u32(SUB_BUF_10, res.wrapping_add(n));
            }
            _ => {}
        },
        34 => {
            push_efc_ovl(m, this, buf, 0);
            buf = buf.wrapping_add(size(m, info));
        }
        35 => {
            call(m, FN_SCREFC_SET_DATA, &[SCREFC, buf]);
        }
        40 => {
            call(m, FN_LIGHT_SET_DATA, &[LIGHT, buf]);
            buf = buf.wrapping_add(size(m, info));
        }
        55 => {
            call(m, FN_LIGHT_SET_DATA, &[LIGHT, buf]);
            let data = m.r_u32(LIGHT_DATA);
            // A null light list is read all the same, as the original does.
            let list = if data != 0 { data.wrapping_add(20) } else { 0 };
            let mut cnt: u32 = 0;
            while cnt < m.r_u32(list) {
                m.step();
                let light = m.r_u32(list.wrapping_add(4 + (cnt << 2)));
                let flags = m.r_u8(light.wrapping_add(1));
                m.w_u8(light.wrapping_add(1), flags | 1);
                cnt += 1;
            }
            buf = buf.wrapping_add(size(m, info));
        }
        36 => {
            call(m, FN_OM_COLOR_DATA_SET, &[OM_COLOR, buf, 0, 255]);
            buf = buf.wrapping_add(size(m, info));
        }
        155 => {
            let id = u32::from(m.r_u8(info + INFO_ID));
            let ty = u32::from(m.r_u8(info + INFO_TYPE));
            call(m, FN_OM_COLOR_DATA_SET, &[OM_COLOR, buf, id, ty]);
            buf = buf.wrapping_add(size(m, info));
        }
        56 => {
            call(m, FN_EFC_COLOR_DATA_SET, &[EFC_COLOR, buf]);
        }
        37 => {
            let n = size(m, info);
            let tex = call32(m, FN_HEAP_MALLOC, &[HEAP, n, 16]);
            let model = m.r_u32(GAME_SW);
            m.w_u32(model.wrapping_add(MODEL_TEX_BUF), tex);
            let model = m.r_u32(GAME_SW);
            let tex = m.r_u32(model.wrapping_add(MODEL_TEX_BUF));
            if tex != 0 {
                let n = size(m, info);
                call(m, FN_MEMCPY, &[tex, buf, n]);
            }
            if m.r_u8(GAME_SCR_NUM) > 1 {
                let model = m.r_u32(GAME_SW);
                let tex = m.r_u32(model.wrapping_add(MODEL_TEX_BUF));
                let model1 = m.r_u32(GAME_SW + SCR_SIZE);
                m.w_u32(model1.wrapping_add(MODEL_TEX_BUF), tex);
            }
        }
        38 => {
            call(m, FN_WATER_CTRL_SET_DATA, &[WATER_CTRL, buf]);
        }
        39 => {
            call(m, FN_IK_AREA_SET, &[IK_AREA, buf]);
        }
        41 => {
            call(m, FN_SET_VOLUME_CURV, &[SND, buf]);
        }
        42 => {
            call(m, FN_RACE_ROUTE_ENTRY, &[RACE_ROUTE, buf]);
        }
        46 => {
            let n = size(m, info);
            call(m, FN_MEMCPY, &[ITEM, buf, n]);
        }
        47 => {
            call(m, FN_ROUND_COURSE_ENTRY, &[ENEMY_PLOT, buf]);
        }
        48 => {
            call(m, FN_INDICATE_AREA_ENTRY, &[ENEMY_PLOT, buf]);
        }
        49 => {
            call(m, FN_LOCAL_MAP_ENTRY, &[WORLD_MAP, buf]);
        }
        51 => {
            push_efc_ovl(m, this, buf, 1);
            buf = buf.wrapping_add(size(m, info));
        }
        53 => {
            call(m, FN_WEP_BREAK_AREA_ENTRY, &[WEAPON_MAN, buf]);
        }
        54 => {
            call(m, FN_ROUTE_SE_SET, &[SND, buf]);
        }
        128 => {
            let group = m.r_u8(info + INFO_GROUP);
            if group == 18
                || (group == 16 && m.r_u8(info + INFO_ID) == 25)
                || (group == 35 && m.r_u8(info + INFO_ID) == 18)
            {
                if !is_language(m, info) {
                    return buf;
                }
                m.w_u8(info + INFO_TYPE, 0);
            }
            let key = tex_key(m, info);
            call(m, FN_SET_VRAM, &[this, buf, 3, key]);
        }
        147 => {
            if m.r_u8(info + INFO_GROUP) == 18 {
                if !is_language(m, info) {
                    return buf;
                }
                m.w_u8(info + INFO_TYPE, 0);
            }
            let key = tex_key(m, info);
            call(m, FN_SET_VRAM, &[this, buf, 1, key]);
        }
        129 => {
            let group = u32::from(m.r_u8(info + INFO_GROUP));
            let key = if group == 19 && m.r_u8(info + INFO_ID) == 1 {
                if !is_language(m, info) {
                    return buf;
                }
                (1 << 8) + group
            } else {
                tex_key(m, info)
            };
            call(m, FN_SET_VRAM, &[this, buf, 0, key]);
        }
        144 => {
            let group = u32::from(m.r_u8(info + INFO_GROUP));
            let key = if group == 19 && m.r_u8(info + INFO_ID) == 2 {
                if !is_language(m, info) && m.r_u8(info + INFO_TYPE) != 0 {
                    return buf;
                }
                (2 << 8) + group
            } else {
                tex_key(m, info)
            };
            call(m, FN_SET_VRAM, &[this, buf, 2, key]);
        }
        130 => {
            let entry = |m: &mut Mem<'_>| {
                let n = m.r_u32(this.wrapping_add(RES_EFFECT_DATA_CNT));
                n.wrapping_mul(RESOURCE_INFO_SIZE)
                    .wrapping_add(this)
                    .wrapping_add(RES_EFFECT_DATA)
            };
            let e = entry(m);
            m.w_u32(e.wrapping_add(RI_RES), buf);
            let id = m.r_u8(info + INFO_ID);
            let e = entry(m);
            m.w_u8(e.wrapping_add(RI_ID), id);
            let ty = m.r_u8(info + INFO_TYPE);
            let e = entry(m);
            m.w_u8(e.wrapping_add(RI_TYPE), ty);
            let n = size(m, info);
            let e = entry(m);
            m.w_u32(e.wrapping_add(RI_SIZE), n);
            let cnt = m.r_u32(this.wrapping_add(RES_EFFECT_DATA_CNT));
            m.w_u32(this.wrapping_add(RES_EFFECT_DATA_CNT), cnt.wrapping_add(1));
            buf = buf.wrapping_add(size(m, info));
        }
        43 => {
            call(m, FN_MEMCPY, &[COCKPIT_DATA, buf, 544]);
        }
        131 => {
            if m.r_u8(SND_INIT_FLAG) == 1 {
                return buf;
            }
            let id = m.r_u8(info + INFO_ID);
            for n in 0..SND_SLOTS {
                let slot = SND + n * SND_SLOT_SIZE;
                if id == m.r_u8(slot + SND_SLOT_ID)
                    && m.r_u8(info + INFO_TYPE) == m.r_u8(slot + SND_SLOT_TYPE)
                {
                    return buf;
                }
            }
            if id == 5 {
                let ty = m.r_u8(info + INFO_TYPE);
                if ty == m.r_u8(SND_PLAYER_ID) & 0xf0 {
                    return buf;
                }
                m.w_u8(SND_PLAYER_ID, ty);
            }
            if m.r_u8(TV_MODE) == 2 {
                if let Some(bit) = pal50_bit(m, info) {
                    // A PAL50 bank is only noted here; link type 157
                    // loads it.
                    let loaded = m.r_u16(SND_PAL50_LOAD);
                    m.w_u16(SND_PAL50_LOAD, loaded | bit);
                    return buf;
                }
            }
            snd_load(m, info, buf);
        }
        192 | 132 | 133 | 134 | 135 | 136 => {
            buf = call32(m, FN_RESOURCE_SET_MAIN, &[this, info, buf, 2]);
        }
        139 | 140 => {
            buf = call32(m, FN_RESOURCE_SET_MAIN, &[this, info, buf, 1]);
        }
        141 => match m.r_u8(info + INFO_ID) {
            2 => {
                push_ptr(m, this, RES_EVSCR_DATA, RES_EVSCR_DATA_CNT, buf);
                buf = buf.wrapping_add(size(m, info));
            }
            0 => {
                push_ptr(m, this, RES_EVCAM_DATA, RES_EVCAM_DATA_CNT, buf);
                buf = buf.wrapping_add(size(m, info));
            }
            1 => {
                buf = call32(m, FN_RESOURCE_SET_MAIN, &[this, info, buf, 2]);
            }
            _ => {}
        },
        153 => {
            push_ptr(m, this, RES_STREAM_DATA, RES_STREAM_DATA_CNT, buf);
            buf = buf.wrapping_add(size(m, info));
        }
        137 | 138 => {
            let group = u32::from(m.r_u8(info + INFO_GROUP));
            let id = u32::from(m.r_u8(info + INFO_ID));
            let ty = u32::from(m.r_u8(info + INFO_TYPE));
            let flag = u32::from(link_type == 137);
            call(
                m,
                FN_CODE_ENTRY,
                &[EM_CTRLCODE_MAN, buf, group, id, ty, flag],
            );
        }
        142 => {
            let group = u32::from(m.r_u8(info + INFO_GROUP));
            let id = u32::from(m.r_u8(info + INFO_ID));
            let ty = u32::from(m.r_u8(info + INFO_TYPE));
            call(m, FN_POS_INFO_ENTRY, &[POS_INFO_MAN, buf, group, id, ty]);
        }
        146 => {
            let ty = u32::from(m.r_u8(info + INFO_TYPE));
            call(m, FN_SEQ_ENTRY, &[MESS_SEQ, buf, ty]);
            buf = buf.wrapping_add(size(m, info));
        }
        148 => {
            if m.r_u8(info + INFO_GROUP) == 0 {
                let id = m.r_u16(FACIAL_ID);
                m.w_u8(info + INFO_ID, id as u8);
            }
            let cnt = m.r_u32(this.wrapping_add(RES_FACIAL_DATA_CNT));
            if (cnt as i32) < 16 {
                let entry = this
                    .wrapping_add(cnt.wrapping_mul(RESOURCE_INFO_SIZE))
                    .wrapping_add(RES_FACIAL_DATA);
                m.w_u32(this.wrapping_add(RES_FACIAL_DATA_CNT), cnt + 1);
                let group = m.r_u8(info + INFO_GROUP);
                m.w_u8(entry.wrapping_add(RI_GROUP), group);
                let id = m.r_u8(info + INFO_ID);
                m.w_u8(entry.wrapping_add(RI_ID), id);
                let ty = m.r_u8(info + INFO_TYPE);
                m.w_u8(entry.wrapping_add(RI_TYPE), ty);
                m.w_u32(entry.wrapping_add(RI_RES), buf);
                buf = buf.wrapping_add(size(m, info));
            }
        }
        149 => {
            let group = u32::from(m.r_u8(info + INFO_GROUP));
            let id = u32::from(m.r_u8(info + INFO_ID));
            let ty = u32::from(m.r_u8(info + INFO_TYPE));
            call(m, FN_ENTRY_CLO, &[MIMESEQ_MAN, buf, group, id, ty]);
        }
        150 => {
            let ty = u32::from(m.r_u8(info + INFO_TYPE));
            let group = u32::from(m.r_u8(info + INFO_GROUP));
            let id = u32::from(m.r_u8(info + INFO_ID));
            let mdr = call32(m, FN_MDR_SEARCH, &[MDR_MAN, group, id, ty]);
            m.w_u32(mdr.wrapping_add(0xc), buf);
            buf = buf.wrapping_add(size(m, info));
        }
        156 => {
            let res = m.r_u32(SAVELOAD_BUF);
            if res != 0 {
                let n = size(m, info);
                call(m, FN_MEMCPY, &[res, buf, n]);
                let n = size(m, info);
                call(m, FN_ICON_ADR_SET, &[SAVELOAD, res, n]);
                let n = size(m, info);
                m.w_u32(SAVELOAD_BUF, res.wrapping_add(n.wrapping_add(15) & !15));
            }
        }
        154 => set_anime_data(m, buf, info),
        193 => {
            let key = tex_key(m, info);
            let c0 = u32::from(m.r_u8(info + INFO_CUSTOM32));
            let c1 = u32::from(m.r_u8(info + INFO_CUSTOM32 + 1));
            let c2 = u32::from(m.r_u8(info + INFO_CUSTOM32 + 2));
            call(m, FN_EFFANIM_LOAD, &[EFF_ANIM, buf, key, c0, c1, c2]);
            buf = buf.wrapping_add(size(m, info));
        }
        151 => {
            match m.r_u8(info + INFO_GROUP) {
                18 => {
                    if !is_language(m, info) {
                        return buf;
                    }
                    m.w_u8(info + INFO_TYPE, 0);
                    let setter = match m.r_u8(info + INFO_ID) {
                        5 => Some(FN_ANIME_CHARIOT),
                        6 => Some(FN_ANIME_BOSS),
                        7 => Some(FN_ANIME_CHARIOT_MOJI),
                        _ => None,
                    };
                    if let Some(setter) = setter {
                        let n = size(m, info);
                        call(m, setter, &[COCKPIT, buf, n]);
                    }
                }
                35 => {
                    let spr = match m.r_u8(info + INFO_ID) {
                        0 => Some(ANM_SPR_0),
                        5 => Some(ANM_SPR_5),
                        18 => Some(ANM_SPR_12),
                        7 => Some(ANM_SPR_7),
                        14 => Some(ANM_SPR_E),
                        16 | 17 => Some(ANM_SPR_10),
                        15 => Some(ANM_SPR_F),
                        3 => {
                            call(m, FN_SHOP_DATA_SET, &[SHOP, buf]);
                            None
                        }
                        8 => {
                            let n = size(m, info);
                            call(m, FN_BRIEFING_MEMO_DATA_SET, &[BRIEFING_MEMO, buf, n]);
                            None
                        }
                        _ => None,
                    };
                    if let Some(spr) = spr {
                        let spr = m.r_u32(spr);
                        call(m, FN_ANM_DATA_SET, &[spr, buf]);
                    }
                }
                16 => match m.r_u8(info + INFO_ID) {
                    98 => {
                        call(m, FN_BRIEFING_TASK_DATA_SET, &[BRIEFING_TASK, buf]);
                    }
                    116 => {
                        call(m, FN_STORY_TASK_DATA_SET, &[STORY_TASK, buf]);
                    }
                    129 => {
                        call(m, FN_RESULT_TASK_DATA_SET, &[RESULT_TASK, buf]);
                    }
                    68 => {
                        call(m, FN_COMPLETE_DEMO_DATA_SET, &[COMPLETE_DEMO, buf]);
                    }
                    _ => {}
                },
                _ => {
                    let id = u32::from(m.r_u8(info + INFO_ID));
                    call(m, FN_PRINTF, &[FMT_LINK_97, id]);
                    return buf;
                }
            }
            buf = buf.wrapping_add(size(m, info));
        }
        157 => {
            if let Some(bit) = pal50_bit(m, info) {
                if m.r_u16(SND_PAL50_LOAD) & bit == 0 {
                    return buf;
                }
            }
            snd_load(m, info, buf);
        }
        _ => {}
    }
    buf
}

/// Link type 154: sprite animation data, by `Group` and `Id`.
fn set_anime_data(m: &mut Mem<'_>, buf: u32, info: u32) {
    let id = m.r_u8(info + INFO_ID);
    match m.r_u8(info + INFO_GROUP) {
        18 => {
            let setter = match id {
                2 => FN_ANIME_DATA_SET,
                8 => FN_ANIME_SALVO,
                _ => return,
            };
            if is_language(m, info) {
                let n = size(m, info);
                call(m, setter, &[COCKPIT, buf, n]);
            }
        }
        19 => match id {
            1 => {
                if is_language(m, info) {
                    let n = size(m, info);
                    call(m, FN_ANIME_MOJI, &[COCKPIT, buf, n]);
                }
            }
            2 => {
                let n = size(m, info);
                call(m, FN_ANIME_ITEM, &[COCKPIT, buf, n]);
            }
            _ => {}
        },
        35 => match id {
            10 => {
                let n = size(m, info);
                let sym = call32(m, FN_SYSTEM_WORK_MALLOC, &[SYSTEM, n, 16]);
                if sym == 0 {
                    return;
                }
                let n = size(m, info);
                call(m, FN_MEMCPY, &[sym, buf, n]);
                let spr = m.r_u32(ANM_SPR_A);
                call(m, FN_ANM_DATA_SET, &[spr, sym]);
                let handle = call32(m, FN_VRAM_GET_TEX_HANDLE, &[VRAM, 0, 2595]);
                if handle != 0 {
                    let spr = m.r_u32(ANM_SPR_A);
                    call(m, FN_TEX_DATA_SET, &[spr, handle]);
                }
            }
            2 => {
                let n = size(m, info);
                let res = call32(m, FN_SYSTEM_WORK_MALLOC, &[SYSTEM, n, 16]);
                let n = size(m, info);
                call(m, FN_MEMCPY, &[res, buf, n]);
                call(m, FN_ANM_DATA_SET, &[ANM_OBJ, res]);
            }
            12 => {
                let res = m.r_u32(SUB_BUF_C);
                let n = size(m, info);
                call(m, FN_MEMCPY, &[res, buf, n]);
                let spr = m.r_u32(ANM_SPR_C);
                call(m, FN_ANM_DATA_SET, &[spr, res]);
                let n = size(m, info);
                m.w_u32(SUB_BUF_C, res.wrapping_add(n));
            }
            13 => sub_anm_data_set(m, info, buf, SUB_BUF_D, BIOGRAPHY),
            16 | 17 => sub_anm_data_set(m, info, buf, SUB_BUF_10, ANM_OBJ2),
            _ => {}
        },
        16 => match id {
            12 => {
                let handle = call32(m, FN_VRAM_GET_TEX_HANDLE, &[VRAM, 0, 3088]);
                if handle == 0 {
                    return;
                }
                let n = size(m, info);
                let res = call32(m, FN_SYSTEM_WORK_MALLOC, &[SYSTEM, n, 16]);
                let n = size(m, info);
                call(m, FN_MEMCPY, &[res, buf, n]);
                let spr = call32(m, FN_SYSTEM_WORK_MALLOC, &[SYSTEM, 4012, 16]);
                m.w_u32(ANM_SPR_TITLE, spr);
                let spr = m.r_u32(ANM_SPR_TITLE);
                call(m, FN_ANM_DATA_SET, &[spr, res]);
                let spr = m.r_u32(ANM_SPR_TITLE);
                call(m, FN_TEX_DATA_SET, &[spr, handle]);
            }
            13 => {
                let n = size(m, info);
                call(m, FN_PALSELECT_DATA_SET_HEAP, &[PALSELECT_TASK, buf, n]);
            }
            24 => {
                let n = size(m, info);
                call(m, FN_TITLE_DATA_SET_HEAP, &[TITLE_TASK, buf, n]);
            }
            25 => {
                if is_language(m, info) {
                    let n = size(m, info);
                    call(m, FN_TITLE_DATA_SET_HEAP2, &[TITLE_TASK, buf, n]);
                }
            }
            _ => {}
        },
        _ => {
            call(m, FN_PRINTF, &[FMT_LINK_9A, u32::from(id)]);
        }
    }
}
