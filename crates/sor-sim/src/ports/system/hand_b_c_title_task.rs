//! Hand ports of `c_title_task` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classTITLE_TASK` members.
const MODE: u32 = 0x0;
const MODE1: u32 = 0x1;
const STEP: u32 = 0x2;
const MODE3: u32 = 0x3;
/// The selected game: stage number << 4 at +0, player number << 4 at +6.
const SELECT: u32 = 0x10;
const TIMER: u32 = 0x1c;

const GAME_SYS_INIT: u32 = 0x0014_0080;
const FADE_TASK: u32 = 0x0050_3b40;
const FADE_OUT: u32 = 0x0021_e780;
const FADE_CHECK: u32 = 0x0021_e8e0;
const BGM_TASK: u32 = 0x0055_5680;
const BGM_PLAY_END_ALL: u32 = 0x002f_76f0;
/// The DVD load handle and its completion check.
const DVD_HANDLE: u32 = 0x004b_e2d0;
const DVD_LOAD_SUB_END_CHECK: u32 = 0x0028_1bc0;
const GET_PLAYER_FILEID: u32 = 0x0013_c8c0;
const GET_STAGE_FILEID: u32 = 0x0013_c860;
const FREE_MAN: u32 = 0x0055_1140;
const FREE_MAN_SORT: u32 = 0x002f_05d0;
const FREE_MEM_LOAD: u32 = 0x002f_0450;
/// Buffer handed to `free_man_sort`.
const FREE_BUF: u32 = 0x004e_cd44;
/// File loaded for player kind 1.
const PLAYER1_EXTRA_FILE: u64 = 0x201;
const TITLE_TRANS: u32 = 0x0013_da70;
/// Game exit mode, and the saved/current scene bytes.
const EXIT_MODE: u32 = 0x004b_e2f8;
const SCENE_SRC: u32 = 0x004b_e2f4;
const SCENE_DST: u32 = 0x004b_e2f7;

/// `move_to_game__15classTITLE_TASKFv` at `0x13e0b0` (704 bytes), decomp `c_title_task/13e0b0_move_to_game.cpp`.
pub fn move_to_game_13e0b0(g: &mut dyn Guest, p0: u32) {
    let r = run_13e0b0(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_13e0b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    let step = m.r_u8(this.wrapping_add(STEP));
    if step < 6 {
        move_step(m, this, step);
    }
    m.call(TITLE_TRANS, &[sx(this), 0, 0], &[]);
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

/// The selection word at `off` in the selected-game record, shifted down.
fn select(m: &mut Mem<'_>, this: u32, off: u32) -> u32 {
    let p = m.r_u32(this.wrapping_add(SELECT));
    u32::from(m.r_u16(p.wrapping_add(off))) >> 4
}

/// One frame of the step machine: each load step falls through to the
/// next once its load is done (or there was nothing to load).
fn move_step(m: &mut Mem<'_>, this: u32, step: u8) {
    if step == 0 {
        m.call(GAME_SYS_INIT, &[sx(this), 0], &[]);
        set_step(m, this, 1);
        m.call(FADE_OUT, &[sx(FADE_TASK), 0x12c, 0, 0, 0, 0x00ff_fffd], &[]);
        m.call(
            BGM_PLAY_END_ALL,
            &[sx(BGM_TASK), 1],
            &[Ps2F32::from_bits(0x3f00_0000)],
        );
        set_step(m, this, 5);
        return;
    }
    if step == 1 {
        if !dvd_done(m) {
            return;
        }
        set_step(m, this, 2);
        let p = m.r_u32(this.wrapping_add(SELECT));
        let player = u64::from(m.r_u8(p.wrapping_add(6)));
        let (fid, _) = m.call(GET_PLAYER_FILEID, &[player, 0], &[]);
        if start_load(m, fid) && !dvd_done(m) {
            return;
        }
    }
    if step == 2 && !dvd_done(m) {
        return;
    }
    if step <= 2 {
        set_step(m, this, 3);
        if select(m, this, 6) == 1 && start_load(m, PLAYER1_EXTRA_FILE) && !dvd_done(m) {
            return;
        }
    }
    if step == 3 && !dvd_done(m) {
        return;
    }
    if step <= 3 {
        set_step(m, this, 4);
        let stage = u64::from(select(m, this, 0) & 0xffff);
        let (fid, _) = m.call(GET_STAGE_FILEID, &[stage], &[]);
        if start_load(m, fid) && !dvd_done(m) {
            return;
        }
    }
    if step == 4 && !dvd_done(m) {
        return;
    }
    if step <= 4 {
        set_step(m, this, 5);
    }
    if m.call(FADE_CHECK, &[sx(FADE_TASK)], &[]).0 != 0 {
        return;
    }
    m.w_u8(EXIT_MODE, 3);
    m.w_u8(this.wrapping_add(MODE), 2);
    m.w_u8(this.wrapping_add(MODE1), 0);
    m.w_u8(this.wrapping_add(STEP), 0);
    m.w_u8(this.wrapping_add(MODE3), 0);
    m.w_u16(this.wrapping_add(TIMER), 0);
    let scene = m.r_u8(SCENE_SRC);
    m.w_u8(SCENE_DST, scene);
}
