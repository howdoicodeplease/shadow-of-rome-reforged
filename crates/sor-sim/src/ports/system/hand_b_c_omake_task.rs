//! Hand ports of `c_omake_task` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classOMAKE_TASK` members.
const MODE: u32 = 0x0;
const MODE1: u32 = 0x1;
const STEP: u32 = 0x2;
const MODE3: u32 = 0x3;
/// The chosen extra battle (1-based, signed byte).
const BATTLE: u32 = 0xfbc;

/// Extra battles: 8 bytes each, rank at +4 and sub-rank at +5.
const BATTLE_TBL: u32 = 0x0049_4be0;
/// Game-state globals.
const PLAYER_NO: u32 = 0x004b_e338;
const STAGE_NO: u32 = 0x004b_e2e8;
const OMAKE_BATTLE: u32 = 0x004b_e318;
const OMAKE_BYTE2: u32 = 0x004b_e319;
const OMAKE_HALF: u32 = 0x004b_e31a;
const SAVE_BYTE: u32 = 0x0055_28c1;
const BEST_SUB: u32 = 0x0055_2504;
const BEST_RANK: u32 = 0x0055_2505;
/// Unlock flags in the save; reaching a better rank clears bits 20..=25.
const SAVE_FLAGS: u32 = 0x0055_2234;
const EXIT_MODE: u32 = 0x004b_e2f8;
const SCENE_SRC: u32 = 0x004b_e2f4;
const SCENE_DST: u32 = 0x004b_e2f7;
/// The stage number that keeps [`OMAKE_HALF`].
const STAGE_ARENA: u16 = 0xf0;

const TITLE_TASK: u32 = 0x004c_4570;
const GAME_SYS_INIT: u32 = 0x0014_0080;
const FADE_TASK: u32 = 0x0050_3b40;
const FADE_OUT: u32 = 0x0021_e780;
const FADE_CHECK: u32 = 0x0021_e8e0;
const BGM_TASK: u32 = 0x0055_5680;
const BGM_PLAY_END_ALL: u32 = 0x002f_76f0;
const BGM_FADE_CK_ALL: u32 = 0x002f_7640;
const DVD_HANDLE: u32 = 0x004b_e2d0;
const DVD_LOAD_SUB_END_CHECK: u32 = 0x0028_1bc0;
const GET_PLAYER_FILEID: u32 = 0x0013_c8c0;
const GET_STAGE_FILEID: u32 = 0x0013_c860;
const FREE_MAN: u32 = 0x0055_1140;
const FREE_MAN_SORT: u32 = 0x002f_05d0;
const FREE_MEM_LOAD: u32 = 0x002f_0450;
const FREE_BUF: u32 = 0x004e_cd44;
const TRANS_GAME: u32 = 0x003f_8960;

/// `chain_to_game__15classOMAKE_TASKFv` at `0x3fb920` (1000 bytes), decomp `c_omake_task/3fb920_chain_to_game.cpp`.
pub fn chain_to_game_3fb920(g: &mut dyn Guest, p0: u32) {
    let r = run_3fb920(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_3fb920(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    if chain_to_game(m, this) {
        m.call(TRANS_GAME, &[sx(this)], &[]);
    }
    (0, Ps2F32::ZERO)
}

fn set_step(m: &mut Mem<'_>, this: u32, step: u8) {
    m.w_u8(this.wrapping_add(STEP), step);
}

fn dvd_done(m: &mut Mem<'_>) -> bool {
    let h = m.r_u32(DVD_HANDLE);
    m.call(DVD_LOAD_SUB_END_CHECK, &[sx(h)], &[]).0 != 0
}

/// Starts loading file `fid` (nothing for a negative id); true when the
/// load was started.
fn start_load(m: &mut Mem<'_>, fid: u64) -> bool {
    if (fid as i64) < 0 {
        return false;
    }
    let buf = m.r_u32(FREE_BUF);
    m.call(FREE_MAN_SORT, &[sx(FREE_MAN), sx(buf), fid, 1, 1], &[]);
    m.call(FREE_MEM_LOAD, &[sx(FREE_MAN), fid, 0, 0], &[]).0 != 0
}

fn clear_save_flags(m: &mut Mem<'_>, bit: u32) {
    let v = m.r_u32(SAVE_FLAGS);
    m.w_u32(SAVE_FLAGS, v & !(1 << bit));
}

/// One frame of the step machine; false once the game is entered (the
/// title transition is then not run).
fn chain_to_game(m: &mut Mem<'_>, this: u32) -> bool {
    let battle = m.r_i8(this.wrapping_add(BATTLE));
    let step = m.r_u8(this.wrapping_add(STEP));
    let player = m.r_i16(PLAYER_NO);
    let rec = BATTLE_TBL.wrapping_add(((i32::from(battle) - 1) as u32).wrapping_mul(8));
    if step >= 6 {
        return true;
    }
    if step == 0 {
        start_battle(m, this, battle as u8, rec);
        return true;
    }
    if step == 1 {
        if !dvd_done(m) {
            return true;
        }
        set_step(m, this, 2);
        let (fid, _) = m.call(GET_PLAYER_FILEID, &[u64::from(player as u8), 0], &[]);
        if start_load(m, fid) && !dvd_done(m) {
            return true;
        }
    }
    if step == 2 && !dvd_done(m) {
        return true;
    }
    if step <= 2 {
        set_step(m, this, 3);
    }
    if step == 3 && !dvd_done(m) {
        return true;
    }
    if step <= 3 {
        set_step(m, this, 4);
        let stage = u64::from(m.r_u16(STAGE_NO) >> 4);
        let (fid, _) = m.call(GET_STAGE_FILEID, &[stage], &[]);
        if start_load(m, fid) && !dvd_done(m) {
            return true;
        }
    }
    if step == 4 && !dvd_done(m) {
        return true;
    }
    if step <= 4 {
        set_step(m, this, 5);
    }
    if m.call(BGM_FADE_CK_ALL, &[sx(BGM_TASK)], &[]).0 != 0 {
        return true;
    }
    if m.call(FADE_CHECK, &[sx(FADE_TASK)], &[]).0 != 0 {
        return true;
    }
    m.w_u8(EXIT_MODE, 3);
    m.w_u8(this.wrapping_add(MODE), 2);
    m.w_u8(this.wrapping_add(MODE1), 0);
    m.w_u8(this.wrapping_add(STEP), 0);
    m.w_u8(this.wrapping_add(MODE3), 0);
    let scene = m.r_u8(SCENE_SRC);
    m.w_u8(SCENE_DST, scene);
    false
}

/// Step 0: records the battle, keeps the best rank reached, starts the fades.
fn start_battle(m: &mut Mem<'_>, this: u32, battle: u8, rec: u32) {
    m.w_u8(OMAKE_BATTLE, battle);
    m.w_u8(OMAKE_BYTE2, 0);
    m.w_u8(SAVE_BYTE, 0);
    m.call(GAME_SYS_INIT, &[sx(TITLE_TASK), 0], &[]);
    if m.r_u16(STAGE_NO) == STAGE_ARENA {
        m.w_u16(OMAKE_HALF, 0);
    }
    m.w_u8(BEST_SUB, 0);
    m.w_u8(BEST_RANK, 0);
    let rank = m.r_u8(rec.wrapping_add(4));
    let best = m.r_u8(BEST_RANK);
    let sub = m.r_u8(rec.wrapping_add(5));
    if best < rank {
        m.w_u8(BEST_RANK, rank);
        m.w_u8(BEST_SUB, sub);
        for bit in 20..=25 {
            clear_save_flags(m, bit);
        }
    } else if best == rank && m.r_u8(BEST_SUB) < sub {
        m.w_u8(BEST_SUB, sub);
        clear_save_flags(m, 25);
    }
    set_step(m, this, 1);
    m.call(
        FADE_OUT,
        &[sx(FADE_TASK), 0xf0, 0, 0, 0xff, 0x00ff_fffd],
        &[],
    );
    m.call(
        BGM_PLAY_END_ALL,
        &[sx(BGM_TASK), 1],
        &[Ps2F32::from_bits(0x4080_0000)],
    );
    set_step(m, this, 5);
}
