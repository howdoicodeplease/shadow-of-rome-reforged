//! Hand ports of `c_actor` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classACTOR` members.
const MODE: u32 = 0x0;
const KIND: u32 = 0x2;
const SUB: u32 = 0x4;
const ATTR: u32 = 0x5;
const GROUP: u32 = 0x8;
const ID: u32 = 0x9;
const VARIANT: u32 = 0xa;
const RNO0: u32 = 0x14;
const RNO1: u32 = 0x15;
const MOD_HEAD: u32 = 0x40;
const MODEL: u32 = 0x50;
const POS: u32 = 0x90;
const ROT: u32 = 0xb0;
const PARTS: u32 = 0x174;
const PARTS_WORK: u32 = 0x260;
const CHAIN: u32 = 0x22c;
const MIMESEQ: u32 = 0x230;
const HIT_R: u32 = 0x300;
const HIT_H: u32 = 0x304;
const HIT_FLAG: u32 = 0x448;
const SCALE: u32 = 0x6a0;
const ALT_PARTS: u32 = 0x6a4;
const WORK: u32 = 0x698;
const BYTE_6A8: u32 = 0x6a8;
const WORD_6B0: u32 = 0x6b0;
/// Four 0x20-byte collision records copied from the actor data.
const COLL: u32 = 0x6e0;

/// Model numbers `(kind, group, id)` of actor kinds 1..63, 4 bytes each.
const KIND_TBL: u32 = 0x0046_5120;
/// Stage-specific tables for kinds 64 and up: (stage i16, table ptr at
/// +4), 8 bytes each, ended by a negative stage.
const STAGE_KIND_TBL: u32 = 0x0046_5210;
const STAGE_NO: u32 = 0x004b_e2e8;
const PLAYER_NO: u32 = 0x004b_e338;
const PLAYER_COSTUME: u32 = 0x004b_e33c;
const FACIAL_SEL: u32 = 0x0053_e30a;
const FACIAL_FRAME: u32 = 0x0053_e320;
/// Hit data `(a0)` and collision data `(v1)` per group, by id.
const HIT_TBL_G0: u32 = 0x0043_b974;
const COLL_TBL_G0: u32 = 0x0043_a824;
const HIT_TBL_G1: u32 = 0x0044_1a10;
const COLL_TBL_G1: u32 = 0x0044_18f0;
const HIT_TBL_G2: u32 = 0x0043_b970;
const COLL_TBL_G2: u32 = 0x0043_a820;

const MDR_MAN: u32 = 0x004b_1bf8;
const INFO_GET_D: u32 = 0x0015_87e0;
const MDR_SEARCH: u32 = 0x0015_8660;
const VRAM: u32 = 0x004e_cd50;
const GET_TEX_HANDLE: u32 = 0x0012_f0a0;
const MODEL_NEED_WORK_SIZE: u32 = 0x0014_e340;
const HEAP: u32 = 0x004b_d6c0;
const HEAP_MALLOC: u32 = 0x0012_c6c0;
const WORK_MAN: u32 = 0x004e_69e0;
const WORK_MAN_FREE: u32 = 0x0016_f030;
const NEW: u32 = 0x0022_6b20;
const VT_BASE: u32 = 0x004b_0940;
const VT_DERIVED: u32 = 0x004b_0950;
const MODEL_INIT: u32 = 0x0015_2730;
const INIT_PARTS_DISP_CONTROL: u32 = 0x0014_e1d0;
const GET_PARTS_NO: u32 = 0x0022_1a70;
const PARTS_DISP_OFF: u32 = 0x0022_1b10;
const PARTS_DISP_CHANGE: u32 = 0x0014_def0;
/// The part hidden on some models (`get_parts_no` key).
const HIDDEN_PART: u32 = 0xfc00_a950;
const CHAIN_GET_WORK_SIZE: u32 = 0x0032_8020;
const CHAIN_INIT: u32 = 0x0032_80f0;
const CHAIN_SET_STATE: u32 = 0x0032_7920;
const RESOURCE: u32 = 0x004b_f9c0;
const GET_FACIAL_INFO: u32 = 0x0013_abd0;
const MIMESEQ_INIT: u32 = 0x0031_c4a0;
const MIMESEQ_SEEK_FRAME: u32 = 0x0031_b940;
const OM_COLOR: u32 = 0x0055_1110;
const COLOR_SET_ACT: u32 = 0x002e_f500;
const ACTOR_MOVE: u32 = 0x002a_c130;

/// `actor_init__10classACTORFv` at `0x2ac740` (2000 bytes), decomp `c_actor/2ac740_actor_init.cpp`.
pub fn actor_init_2ac740(g: &mut dyn Guest, p0: u32) {
    let r = run_2ac740(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_2ac740(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    actor_init(m, this);
    (0, Ps2F32::ZERO)
}

/// The `(kind, group, id)` model triple of the actor.
fn model_no(m: &mut Mem<'_>, this: u32) -> (u8, u8, u8) {
    let kind = m.r_u8(this.wrapping_add(KIND));
    if kind == 0 {
        let group = m.r_u8(this.wrapping_add(GROUP));
        let id = m.r_u8(this.wrapping_add(ID));
        return (if group != 0 { 3 } else { 2 }, group, id);
    }
    let rec = if kind < 64 {
        KIND_TBL.wrapping_add(u32::from(kind) << 2)
    } else {
        // Kinds 64 and up come from the current stage's table; with no
        // entry for the stage the record is read from address 0.
        let stage = m.r_u16(STAGE_NO);
        let mut ent = STAGE_KIND_TBL;
        let mut rec = 0;
        loop {
            let st = m.r_i16(ent);
            if st < 0 {
                break;
            }
            if st as u16 == stage {
                let tbl = m.r_u32(ent.wrapping_add(4));
                rec = tbl.wrapping_add((u32::from(kind) - 0x40) << 2);
                break;
            }
            ent = ent.wrapping_add(8);
        }
        rec
    };
    let k = m.r_u8(rec);
    let group = m.r_u8(rec.wrapping_add(1));
    let id = m.r_u8(rec.wrapping_add(2));
    (k, group, id)
}

/// The texture key of the model: a few models share another's textures.
fn tex_key(group: u8, id: u8, costume: u8) -> u32 {
    let c = u32::from(costume) << 16;
    match (group, id) {
        (2, 0x2d) => c + 0x2c02,
        (4, 0xd) => c + 0xc04,
        (2, 0x32) => c + 0x3102,
        (4, 0xbe) => c + 0x7fff + 0x3c05,
        (4, 0xca) => c + 0x2202,
        _ => c + (u32::from(id) << 8) + u32::from(group),
    }
}

fn hide_part(m: &mut Mem<'_>, model: u32) {
    let (no, _) = m.call(GET_PARTS_NO, &[sx(model), sx(HIDDEN_PART)], &[]);
    m.call(PARTS_DISP_OFF, &[sx(model), no], &[]);
}

fn actor_init(m: &mut Mem<'_>, this: u32) {
    let at = |o: u32| this.wrapping_add(o);
    let rno0 = m.r_u8(at(RNO0));
    m.w_u8(at(RNO0), rno0.wrapping_add(1));
    m.w_u8(at(RNO1), 0);
    m.w_u8(at(MODE), 7);
    m.w_u8(at(BYTE_6A8), 0);
    let (kind, group, mut id) = model_no(m, this);
    let mut costume = 0u8;
    if kind == 2 && group == 0 {
        // The player's own model and costume.
        id = m.r_u8(PLAYER_NO);
        costume = m.r_u8(PLAYER_COSTUME);
    }
    m.call(
        INFO_GET_D,
        &[
            sx(MDR_MAN),
            sx(this),
            u64::from(group),
            u64::from(id),
            u64::from(costume),
        ],
        &[],
    );
    let key = tex_key(group, id, costume);
    let (tex, _) = m.call(GET_TEX_HANDLE, &[sx(VRAM), u64::from(kind), sx(key)], &[]);

    let head = m.r_u32(at(MOD_HEAD));
    let (size, _) = m.call(MODEL_NEED_WORK_SIZE, &[sx(head), 0], &[]);
    let (work, _) = m.call(HEAP_MALLOC, &[sx(HEAP), size, 0x10], &[]);
    m.w_u32(at(WORK), work as u32);
    if m.r_u32(at(WORK)) == 0 {
        m.call(WORK_MAN_FREE, &[sx(WORK_MAN), sx(this)], &[]);
        return;
    }
    let (obj, _) = m.call(NEW, &[0x1c0, sx(at(MODEL))], &[]);
    if obj != 0 {
        let obj = obj as u32;
        m.w_u32(obj.wrapping_add(0x1b0), VT_BASE);
        m.w_u32(obj.wrapping_add(0x1b0), VT_DERIVED);
    }
    let head = m.r_u32(at(MOD_HEAD));
    let work = m.r_u32(at(WORK));
    m.call(
        MODEL_INIT,
        &[sx(at(MODEL)), sx(head), tex, sx(work), 0x1c00],
        &[],
    );
    m.w_u32(at(PARTS), at(PARTS_WORK));
    let sub = u64::from(m.r_u8(at(SUB)));
    m.call(
        INIT_PARTS_DISP_CONTROL,
        &[sx(at(MODEL)), u64::from(group), u64::from(id), sub],
        &[],
    );

    if group < 3 || group == 8 {
        if group == 0 && id == 0x10 && costume == 1 {
            hide_part(m, at(MODEL));
        }
        if group == 2 && id == 0xf1 {
            hide_part(m, at(MODEL));
        }
    }
    if group == 2 && matches!(id, 4 | 9 | 0xa) {
        let on = u64::from(m.r_i8(at(ALT_PARTS)) != 0);
        m.call(PARTS_DISP_CHANGE, &[sx(at(MODEL)), on, 9], &[]);
    }

    m.w_u32(at(POS + 8), 0);
    m.w_u32(at(POS + 4), 0);
    m.w_u32(at(POS), 0);
    m.w_u16(at(ROT), 0);
    m.w_u16(at(ROT + 2), 0);
    m.w_u16(at(ROT + 4), 0);
    m.w_u16(at(SCALE), 0x100);
    m.w_u32(at(WORD_6B0), 0);
    let idx = u32::from(id) << 2;
    let (hit, coll) = match group {
        0 => (m.r_u32(HIT_TBL_G0), m.r_u32(COLL_TBL_G0)),
        1 => (
            m.r_u32(HIT_TBL_G1.wrapping_add(idx)),
            m.r_u32(COLL_TBL_G1.wrapping_add(idx)),
        ),
        2 => (
            m.r_u32(HIT_TBL_G2.wrapping_add(idx)),
            m.r_u32(COLL_TBL_G2.wrapping_add(idx)),
        ),
        _ => (0, 0),
    };
    if hit != 0 {
        let h = m.r_i16(hit);
        m.w_i16(at(HIT_H), h);
        let r = m.r_i16(hit.wrapping_add(2));
        m.w_f32(at(HIT_R), Ps2F32::from_i32(i32::from(r)));
        let flag = m.r_u64(hit.wrapping_add(8));
        m.w_u64(at(HIT_FLAG), flag);
    }
    if coll != 0 {
        let src = m.r_u32(coll.wrapping_add(0x14));
        if src != 0 {
            copy_coll(m, at(COLL), src);
        }
    }

    chain_and_face(m, this);

    if group == 8 {
        if id >= 128 {
            let f = m.r_u32(at(MODEL));
            m.w_u32(at(MODEL), f | 4);
        }
        let lit = u64::from(m.r_u8(at(ATTR)) & 0xc0 == 0x40);
        m.call(COLOR_SET_ACT, &[sx(OM_COLOR), sx(this), lit], &[]);
    }
    m.call(ACTOR_MOVE, &[sx(this)], &[]);
}

/// Copies the four collision records: per 0x20 bytes, four bytes, a word,
/// and the four floats at +0x10 (as raw bits).
fn copy_coll(m: &mut Mem<'_>, dst: u32, src: u32) {
    for k in 0..4u32 {
        let (d, s) = (dst.wrapping_add(0x20 * k), src.wrapping_add(0x20 * k));
        for b in 0..4 {
            let v = m.r_u8(s.wrapping_add(b));
            m.w_u8(d.wrapping_add(b), v);
        }
        let w = m.r_u32(s.wrapping_add(4));
        m.w_u32(d.wrapping_add(4), w);
        let fl: [u32; 4] = core::array::from_fn(|i| m.r_u32(s.wrapping_add(0x10 + 4 * i as u32)));
        for (i, v) in fl.into_iter().enumerate() {
            m.w_u32(d.wrapping_add(0x10 + 4 * i as u32), v);
        }
    }
}

/// The model's chain (hair/cloth) and facial animation, when it has them.
fn chain_and_face(m: &mut Mem<'_>, this: u32) {
    let at = |o: u32| this.wrapping_add(o);
    let group = u64::from(m.r_u8(at(GROUP)));
    let id = u64::from(m.r_u8(at(ID)));
    let var = u64::from(m.r_u8(at(VARIANT)));
    let (info, _) = m.call(MDR_SEARCH, &[sx(MDR_MAN), group, id, var], &[]);
    if info == 0 {
        return;
    }
    let info = info as u32;
    let chain_head = m.r_u32(info.wrapping_add(0xc));
    if chain_head != 0 {
        let (size, _) = m.call(CHAIN_GET_WORK_SIZE, &[sx(chain_head)], &[]);
        let (chain, _) = m.call(HEAP_MALLOC, &[sx(HEAP), size, 0x10], &[]);
        m.w_u32(at(CHAIN), chain as u32);
        let chain = m.r_u32(at(CHAIN));
        if chain != 0 {
            let head = m.r_u32(info.wrapping_add(0xc));
            m.call(CHAIN_INIT, &[sx(chain), sx(head)], &[]);
            let chain = m.r_u32(at(CHAIN));
            m.call(CHAIN_SET_STATE, &[sx(chain), 1, 0xb4], &[]);
        }
    }
    let group = u64::from(m.r_u8(at(GROUP)));
    let id = u64::from(m.r_u8(at(ID)));
    let sel = u64::from(m.r_u8(FACIAL_SEL));
    let (face, _) = m.call(GET_FACIAL_INFO, &[sx(RESOURCE), group, id, sel], &[]);
    let frame = m.r_u16(FACIAL_FRAME);
    if face == 0 {
        return;
    }
    let data = m.r_u32((face as u32).wrapping_add(4));
    m.w_u32(info.wrapping_add(0x10), data);
    let (seq, _) = m.call(HEAP_MALLOC, &[sx(HEAP), 0x80, 0x10], &[]);
    m.w_u32(at(MIMESEQ), seq as u32);
    let seq = m.r_u32(at(MIMESEQ));
    if seq == 0 {
        return;
    }
    let data = m.r_u32(info.wrapping_add(0x10));
    m.call(MIMESEQ_INIT, &[sx(seq), sx(data), sx(at(MODEL))], &[]);
    if frame > 0 {
        let seq = m.r_u32(at(MIMESEQ));
        m.call(MIMESEQ_SEEK_FRAME, &[sx(seq), u64::from(frame)], &[]);
    }
}
