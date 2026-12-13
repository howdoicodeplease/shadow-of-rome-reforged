//! Hand ports of `em23` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// Pointer to the berserk effect work (`$gp - 0x6a8c`).
const BERSERK_WORK: u32 = 0x004b_1fe4;
/// Its members: active flag, effect on, effect timer, effect handle.
const BW_ACTIVE: u32 = 0x8;
const BW_TIMER: u32 = 0x22;
const BW_ON: u32 = 0x24;
const BW_EFFECT: u32 = 0x28;
/// `classSCREFC` effect work members touched here.
const FX_STOP: u32 = 0x3;
const FX_LAYER: u32 = 0x34;
const FX_COLOR: u32 = 0x48;
const FX_ALPHA: u32 = 0x4d;

/// `classEMNPC_CORE` members.
const NO: u32 = 0x1;
const SUB: u32 = 0x2;
const MODEL_WORK: u32 = 0xe0;
const MOTION: u32 = 0x21c;
const STEP: u32 = 0x73b;

const WORK_MAN: u32 = 0x004e_69e0;
const GET_PL_WORK_ADR: u32 = 0x0016_e300;
const COM_WEP_EX_MOTION_SET: u32 = 0x001b_6e60;
const SCREFC: u32 = 0x0054_7280;
const SCREFC_CREATE: u32 = 0x002e_6170;
const FRAME_NO_GET: u32 = 0x0023_e530;
const SE_CALL_SETID_COM: u32 = 0x0022_ae70;
/// `classMOTION` virtual slots: `set(no, blend)` and `end_check(arg)`.
const VT_SET: u32 = 0x10;
const VT_END_CHECK: u32 = 0xc;

/// `em23_special_berserk__FP15classEMNPC_CORE` at `0x3d55a0` (552 bytes), decomp `em23/3d55a0_em23_special_berserk.cpp`.
pub fn em23_special_berserk_3d55a0(g: &mut dyn Guest, p0: u32) {
    let r = run_3d55a0(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_3d55a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let em = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    special_berserk(m, em);
    (0, Ps2F32::ZERO)
}

/// A virtual call through `obj`'s vtable slot at byte offset `slot`.
fn vcall(m: &mut Mem<'_>, obj: u32, slot: u32, args: &[u64]) -> u64 {
    let vt = m.r_u32(obj);
    let f = m.r_u32(vt.wrapping_add(slot));
    let mut a = vec![sx(obj)];
    a.extend_from_slice(args);
    m.call(f, &a, &[]).0
}

/// The berserk work; the original reloads the pointer before each use.
fn work(m: &mut Mem<'_>) -> u32 {
    m.r_u32(BERSERK_WORK)
}

/// The effect handle in the berserk work.
fn effect(m: &mut Mem<'_>) -> u32 {
    let w = work(m);
    m.r_u32(w.wrapping_add(BW_EFFECT))
}

fn special_berserk(m: &mut Mem<'_>, em: u32) {
    let at = |o: u32| em.wrapping_add(o);
    m.call(GET_PL_WORK_ADR, &[sx(WORK_MAN), 0, 0], &[]);
    match m.r_u8(at(STEP)) {
        0 => {
            let w = work(m);
            m.w_u8(w.wrapping_add(BW_ACTIVE), 1);
            let w = work(m);
            m.w_u8(w.wrapping_add(BW_ON), 1);
            let w = work(m);
            m.w_u16(w.wrapping_add(BW_TIMER), 0x708);
            let step = m.r_u8(at(STEP));
            m.w_u8(at(STEP), step.wrapping_add(1));
            m.call(COM_WEP_EX_MOTION_SET, &[sx(em), 4, 0xb0], &[]);
            let mot = m.r_u32(at(MOTION));
            vcall(m, mot, VT_SET, &[0xae4, 0x40]);
            let (fx, _) = m.call(SCREFC_CREATE, &[sx(SCREFC), 0x16, 1], &[]);
            let w = work(m);
            m.w_u32(w.wrapping_add(BW_EFFECT), fx as u32);
            let fx = effect(m);
            if fx == 0 {
                return;
            }
            m.w_u8(fx.wrapping_add(FX_STOP), 0);
            for i in (0..10u32).filter(|&i| i != 4) {
                let fx = effect(m);
                m.w_u8(fx.wrapping_add(i).wrapping_add(FX_LAYER), 0);
            }
            let fx = effect(m);
            m.w_u32(fx.wrapping_add(FX_COLOR), 0x0020_2064);
            let fx = effect(m);
            m.w_u8(fx.wrapping_add(FX_ALPHA), 0x96);
        }
        1 => {
            for (frame, se) in [(0x72u64, 0x3223_0900u64), (0x12a, 0x3123_0900)] {
                let mot = m.r_u32(at(MOTION));
                if m.call(FRAME_NO_GET, &[sx(mot), 0], &[]).0 == frame {
                    let mw = m.r_u32(at(MODEL_WORK));
                    let no = u64::from(m.r_u8(at(NO)));
                    let sub = u64::from(m.r_u8(at(SUB)));
                    let pos = sx(mw.wrapping_add(0x2b0));
                    m.call(SE_CALL_SETID_COM, &[se, sx(em), no, sub, pos, 0, 0, 0], &[]);
                }
            }
            let mot = m.r_u32(at(MOTION));
            if m.call(FRAME_NO_GET, &[sx(mot), 0], &[]).0 == 0x12c {
                let fx = effect(m);
                if fx != 0 && m.r_u8(fx.wrapping_add(FX_STOP)) == 0 {
                    m.w_u8(fx.wrapping_add(FX_STOP), 1);
                }
            }
            let mot = m.r_u32(at(MOTION));
            if vcall(m, mot, VT_END_CHECK, &[0]) != 0 {
                let w = work(m);
                m.w_u8(w.wrapping_add(BW_ACTIVE), 0);
            }
        }
        _ => {}
    }
}
