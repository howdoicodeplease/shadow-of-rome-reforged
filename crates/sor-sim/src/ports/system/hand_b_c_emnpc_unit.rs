//! Hand ports of `c_emnpc_unit` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{rem_u32, sx, Mem};
use sor_ps2::Ps2F32;

/// `classEMNPC_UNIT` members.
const AREA: u32 = 0x44;
const POS: u32 = 0x50;
const MAP_BIT: u32 = 0x84;
/// The embedded `classEM_CONTROLLER`.
const CTRL: u32 = 0x90;
const CTRL_ACTIVE: u32 = 0x6cc;
const CTRL_PENDING: u32 = 0x6ce;
const MODE: u32 = 0x6bc;
const BLINK_RESET: u32 = 0xca0;
const BLINK_COUNT: u32 = 0xca2;
const BLINK_FLAG: u32 = 0xca4;

/// Mode handlers `(unit, controller)`, indexed by [`MODE`].
const MODE_TBL: u32 = 0x0045_9ba0;
const PREPARE: u32 = 0x0023_7470;
const EMC_MAIN_EXEC: u32 = 0x0023_1720;
const AFTER: u32 = 0x0023_7430;
/// `classWORLD_MAP` instance and its queries.
const WORLD_MAP: u32 = 0x0052_6f20;
const MAP_LINK_AREA_IN_CHECK: u32 = 0x0028_8eb0;
const APPEAR_POINT_INFO_CALC: u32 = 0x0028_96c0;
/// The game's random seed.
const RAND_SEED: u32 = 0x004e_c270;
/// The current area number (u16).
const CUR_AREA: u32 = 0x004b_e2e8;
const ENEMY_MAN: u32 = 0x004e_7ce0;
const UNIT_CHANGE_MODEL: u32 = 0x001d_26d0;
const WALL_ADJ: u32 = 0x0028_c2b0;

/// `unit_move__15classEMNPC_UNITFv` at `0x28d0d0` (492 bytes), decomp `c_emnpc_unit/28d0d0_unit_move.cpp`.
pub fn unit_move_28d0d0(g: &mut dyn Guest, p0: u32) {
    let r = run_28d0d0(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_28d0d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    unit_move(m, this);
    (0, Ps2F32::ZERO)
}

fn unit_move(m: &mut Mem<'_>, this: u32) {
    let at = |o: u32| this.wrapping_add(o);
    let ctrl = at(CTRL);
    if m.r_i8(at(CTRL_ACTIVE)) == 0 && m.r_i8(at(CTRL_PENDING)) == 0 {
        return;
    }
    m.call(PREPARE, &[sx(ctrl)], &[]);
    m.call(EMC_MAIN_EXEC, &[sx(ctrl)], &[]);
    m.call(AFTER, &[sx(ctrl)], &[]);
    if m.r_i8(at(CTRL_ACTIVE)) != 0 {
        return;
    }

    let mode = m.r_u32(at(MODE));
    let handler = m.r_u32(MODE_TBL.wrapping_add(mode << 2));
    m.call(handler, &[sx(this), sx(ctrl)], &[]);

    let count = m.r_i16(at(BLINK_COUNT));
    m.w_i16(at(BLINK_COUNT), count.wrapping_sub(1));
    let flag = m.r_u8(at(BLINK_FLAG));
    if count == 0 {
        let reset = m.r_i16(at(BLINK_RESET));
        m.w_i16(at(BLINK_COUNT), reset);
        m.w_u8(at(BLINK_FLAG), flag | 1);
    } else {
        m.w_u8(at(BLINK_FLAG), flag & !1);
    }

    if relocate(m, this) {
        let area = m.r_u32(at(AREA));
        if area == u32::from(m.r_u16(CUR_AREA)) {
            m.call(UNIT_CHANGE_MODEL, &[sx(ENEMY_MAN), sx(this)], &[]);
        }
    } else {
        m.call(WALL_ADJ, &[sx(this)], &[]);
    }
}

/// Moves the unit to a random appear point of the linked area when it has
/// left its own; true when it was moved.
fn relocate(m: &mut Mem<'_>, this: u32) -> bool {
    let area = m.r_u32(this.wrapping_add(AREA));
    let pos = this.wrapping_add(POS);
    let (link, _) = m.call(
        MAP_LINK_AREA_IN_CHECK,
        &[sx(WORLD_MAP), sx(area), sx(pos)],
        &[],
    );
    if link == 0 {
        return false;
    }
    let link = link as u32;
    let bit = m.r_u8(this.wrapping_add(MAP_BIT));
    let mask = m.r_u8(link.wrapping_add(1));
    if u32::from(mask) & (1u32 << (bit & 31)) != 0 {
        return false;
    }
    let new_area = m.r_u32(link.wrapping_add(8));
    let a2 = m.r_u32(link.wrapping_add(0xc));
    let (info, _) = m.call(
        APPEAR_POINT_INFO_CALC,
        &[sx(WORLD_MAP), sx(new_area), sx(a2)],
        &[],
    );
    if info == 0 {
        return false;
    }
    let info = info as u32;
    if m.r_u32(info.wrapping_add(0xc)) == 0 {
        return false;
    }
    let seed = m.r_u32(RAND_SEED);
    let seed = (seed.rotate_left(1).wrapping_add(1)) ^ 0x873c_a9e5;
    m.w_u32(RAND_SEED, seed);
    let n = m.r_u32(info.wrapping_add(8));
    let points = m.r_u32(info.wrapping_add(0xc));
    let p = m.r_u128(points.wrapping_add(rem_u32(seed, n) << 4));
    m.w_u128(pos, p);
    m.w_u32(this.wrapping_add(AREA), new_area);
    true
}
