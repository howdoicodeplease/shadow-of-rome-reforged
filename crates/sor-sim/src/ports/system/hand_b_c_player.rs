//! Hand ports of `c_player` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// Per-player-kind byte table (`$gp - 0x7fc0`), indexed by `this+0xc`.
const PL_KIND_TBL: u32 = 0x004b_0ab0;
/// `classMDR_MAN` instance (`$gp - 0x6e78`).
const MDR_MAN: u32 = 0x004b_1bf8;
const INFO_GET: u32 = 0x0015_8890;
const PRINT: u32 = 0x0012_6f60;
const NO_INFO_MSG: u32 = 0x0049_dfa0;
const VRAM: u32 = 0x004e_cd50;
const GET_TEX_HANDLE: u32 = 0x0012_f0a0;
const MODEL_NEED_WORK_SIZE: u32 = 0x0014_e340;
const HEAP: u32 = 0x004b_d6c0;
const HEAP_MALLOC: u32 = 0x0012_c6c0;
const WORK_MAN: u32 = 0x004e_69e0;
const WORK_MAN_FREE: u32 = 0x0016_f030;
const NEW: u32 = 0x0022_6b20;
const MODEL_INIT: u32 = 0x0015_2730;
const INIT_PARTS_DISP_CONTROL: u32 = 0x0014_e1d0;
const SET_WHITE_BREATH: u32 = 0x002e_8110;
const SET_BODY_STEAM: u32 = 0x002e_7f90;
/// Effect colour/period word read for both effects.
const FX_PARAM: u32 = 0x004e_481c;
/// Vtables stored into the placement-new'd object (base, then derived).
const VT_BASE: u32 = 0x004b_0940;
const VT_DERIVED: u32 = 0x004b_0950;

/// `classPLAYER` members.
const ACTIVE: u32 = 0x0;
const NO: u32 = 0x1;
const ID: u32 = 0x2;
const GROUP: u32 = 0x3;
const TYPE: u32 = 0x4;
const KIND: u32 = 0xc;
const MOD_HEAD: u32 = 0x40;
const MODEL: u32 = 0x50;
const MODEL_POS: u32 = 0x90;
const MODEL_OLD_POS: u32 = 0xa0;
const MODEL_ROT: u32 = 0xb0;
const PARTS: u32 = 0x174;
const PARTS_WORK: u32 = 0x260;
const POS: u32 = 0x390;
const ROT: u32 = 0x3a0;
const WORK: u32 = 0x7c0;

/// `player_init__11classPLAYERFiiiP12PL_START_POS` at `0x14d2a0` (616 bytes), decomp `c_player/14d2a0_player_init.cpp`.
pub fn player_init_14d2a0(g: &mut dyn Guest, p0: u32, p1: i32, p2: i32, p3: i32, p4: u32) {
    let r = run_14d2a0(
        g,
        &[
            sx(p0),
            p1 as i64 as u64,
            p2 as i64 as u64,
            p3 as i64 as u64,
            sx(p4),
        ],
        &[],
    );
    let _ = r;
}

pub(super) fn run_14d2a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let arg = |i: usize| int.get(i).copied().unwrap_or(0);
    let (this, id, group, ty, start) = (
        arg(0) as u32,
        arg(1) as u8,
        arg(2) as u8,
        arg(3) as u8,
        arg(4) as u32,
    );
    let m = &mut Mem::with_args(g, int, float);
    player_init(m, this, id, group, ty, start);
    (0, Ps2F32::ZERO)
}

/// Calls `f(this, &v, ...)` with the vector `v` in a stack frame.
fn call_with_vec(m: &mut Mem<'_>, f: u32, this: u32, v: [u32; 4], rest: &[u64], fl: &[Ps2F32]) {
    let fp = m.enter(0x10);
    for (i, w) in v.iter().enumerate() {
        m.w_u32(fp + 4 * i as u32, *w);
    }
    let mut a = vec![sx(this), sx(fp)];
    a.extend_from_slice(rest);
    super::lcall(m, fp, 0x10, f, &a, fl);
    m.leave(fp);
}

fn player_init(m: &mut Mem<'_>, this: u32, id: u8, group: u8, ty: u8, start: u32) {
    let at = |o: u32| this.wrapping_add(o);
    m.w_u8(at(ID), id);
    m.w_u8(at(GROUP), group);
    m.w_u8(at(TYPE), ty);
    let kind = m.r_u32(at(KIND));
    let b = m.r_u8(PL_KIND_TBL.wrapping_add(kind));
    m.w_u8(at(0x6c2), b);
    if m.call(INFO_GET, &[sx(MDR_MAN), sx(this)], &[]).0 == 0 {
        let no = u64::from(m.r_u8(at(NO)));
        let id = u64::from(m.r_u8(at(ID)));
        m.call(PRINT, &[sx(NO_INFO_MSG), no, id], &[]);
    }
    let group = u32::from(m.r_u8(at(GROUP)));
    let id = u32::from(m.r_u8(at(ID)));
    let tex_key = (group << 16).wrapping_add(id << 8);
    let (tex, _) = m.call(GET_TEX_HANDLE, &[sx(VRAM), 2, sx(tex_key)], &[]);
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
        &[sx(at(MODEL)), sx(head), tex, sx(work), 0x4000],
        &[],
    );
    m.w_u32(at(PARTS), at(PARTS_WORK));
    let no = u64::from(m.r_u8(at(NO)));
    let id = u64::from(m.r_u8(at(ID)));
    let ty = u64::from(m.r_u8(at(TYPE)));
    m.call(INIT_PARTS_DISP_CONTROL, &[sx(at(MODEL)), no, id, ty], &[]);

    // (0, -2, 16, 1) and (0, 5, -4, 1).
    let p = u64::from(m.r_u16(FX_PARAM));
    let half = Ps2F32::from_bits(0x3f00_0000);
    call_with_vec(
        m,
        SET_WHITE_BREATH,
        this,
        [0, 0xc000_0000, 0x4180_0000, 0x3f80_0000],
        &[0xa, p, 0xff],
        &[half],
    );
    let p = sx(m.r_u32(FX_PARAM));
    call_with_vec(
        m,
        SET_BODY_STEAM,
        this,
        [0, 0x40a0_0000, 0xc080_0000, 0x3f80_0000],
        &[0x4_0c49, p],
        &[],
    );

    m.w_u32(at(0x320), 0);
    m.w_u32(at(0x324), 0);
    m.w_u8(at(ACTIVE), 1);
    for i in 0..3u32 {
        let v = m.r_u32(start.wrapping_add(4 * i));
        for base in [MODEL_OLD_POS, MODEL_POS, POS] {
            m.w_u32(at(base + 4 * i), v);
        }
    }
    for base in [MODEL_OLD_POS, MODEL_POS, POS] {
        m.w_u32(at(base + 0xc), 0x3f80_0000);
    }
    m.w_u16(at(MODEL_ROT), 0);
    m.w_u16(at(ROT), 0);
    let ry = m.r_u16(start.wrapping_add(0xc));
    m.w_u16(at(MODEL_ROT + 2), ry);
    m.w_u16(at(ROT + 2), ry);
    m.w_u16(at(MODEL_ROT + 4), 0);
    m.w_u16(at(ROT + 4), 0);
    m.w_u8(at(0x450), 0);
    m.w_u8(at(0x451), 0xe);
    m.w_u8(at(0x452), 0xe);
    m.w_u8(at(0x4d2), 1);
    m.w_u8(at(0x4d3), 1);
}
