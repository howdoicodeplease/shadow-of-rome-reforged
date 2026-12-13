//! Ports of `c_game_task` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classWORK_MAN::work_clear`.
const WORK_CLEAR: u32 = 0x16f5a0;
/// `classPAD::vib_reset(int)`.
const VIB_RESET: u32 = 0x12d0d0;
/// `secall_clear(unsigned char)`.
const SECALL_CLEAR: u32 = 0x229d50;
/// `sevol_clear()`.
const SEVOL_CLEAR: u32 = 0x229d00;
/// `classBGM_TASK::bgm_play_end_all(unsigned char, float)`.
const BGM_PLAY_END_ALL: u32 = 0x2f76f0;
/// `classBGM_TASK::bgm_fade_ck_all`.
const BGM_FADE_CK_ALL: u32 = 0x2f7640;
/// `classTASK::sleep(unsigned char)`.
const TASK_SLEEP: u32 = 0x12e190;
/// `classTASK::chain(void (*)())`.
const TASK_CHAIN: u32 = 0x12e1d0;
/// `classSAVEDATA::set_scene_no(unsigned short, unsigned short)`.
const SET_SCENE_NO: u32 = 0x2f24d0;
/// `classMESSAGE::queue_update(short, unsigned char)`.
const QUEUE_UPDATE: u32 = 0x2185b0;
/// `classSAVEDATA::Load_RestartData`.
const LOAD_RESTART_DATA: u32 = 0x2f1a10;
/// `classSAVEDATA::Load_ContinueData`.
const LOAD_CONTINUE_DATA: u32 = 0x2f19c0;
/// `classENEMY_MAN::world_init`.
const ENEMY_WORLD_INIT: u32 = 0x1d7010;
/// `classWEAPON_MAN::world_init`.
const WEAPON_WORLD_INIT: u32 = 0x308930;
/// `classWORLD_ROUTE::all_area_resume`.
const ALL_AREA_RESUME: u32 = 0x297b40;

// Objects.
const WORK_MAN: u32 = 0x4e69e0;
const PAD: u32 = 0x4bc400;
const BGM_TASK: u32 = 0x555680;
const MAIN_TASK: u32 = 0x4bd720;
const MESSAGE: u32 = 0x4f0830;
const SAVEDATA: u32 = 0x551c00;
const RESTART_DATA: u32 = 0x5542c0;
const CONTINUE_DATA: u32 = 0x552f60;
const ENEMY_MAN: u32 = 0x4e7ce0;
const WEAPON_MAN: u32 = 0x5558d0;
const WORLD_ROUTE: u32 = 0x526f50;

// Game state.
/// Pause/system flag word.
const SYS_FLAGS: u32 = 0x4ea16c;
/// The ten flag words `flag_clear` zeroes, in the order it stores them.
const CLEARED_FLAGS: [u32; 10] = [
    0x4ea184, 0x4ea170, 0x4ea188, 0x4ea174, 0x4ea18c, 0x4ea178, 0x4ea190, 0x4ea17c, 0x4ea194,
    0x4ea180,
];
const SCENE_NO: u32 = 0x4be2e4;
const AREA_NO: u32 = 0x4be2e8;
const AREA_NO_NEXT: u32 = 0x4be2ea;
const AREA_NO_OLD: u32 = 0x4be2ee;
const AREA_SUB: u32 = 0x4be2f4;
const AREA_SUB_NEXT: u32 = 0x4be2f5;
const AREA_SUB_OLD: u32 = 0x4be2f7;
const EXIT_MODE: u32 = 0x4be2f8;
const EXIT_SUB_MODE: u32 = 0x4be2f9;
const OMAKE_KIND: u32 = 0x4be318;
const PLAYER_STATE: u32 = 0x4be338;
const SAVE_AREA_FLAG: u32 = 0x552657;
const WORLD_FLAG: u32 = 0x507ec7;
const RESTART_SCENE: u32 = 0x554d2c;
const CONTINUE_SCENE: u32 = 0x5539cc;

// Task entry points chained to.
const TASK_TITLE: u32 = 0x1405c0;
const TASK_CREDITS: u32 = 0x3f7220;
const TASK_21A7B0: u32 = 0x21a7b0;
const TASK_2F72B0: u32 = 0x2f72b0;
const TASK_GAME: u32 = 0x144150;
const TASK_30E3B0: u32 = 0x30e3b0;
const TASK_336A90: u32 = 0x336a90;
const TASK_348BD0: u32 = 0x348bd0;
const TASK_3641E0: u32 = 0x3641e0;
const TASK_3DDA90: u32 = 0x3dda90;
const TASK_3F87C0: u32 = 0x3f87c0;
const TASK_2ED3C0: u32 = 0x2ed3c0;
const TASK_3118D0: u32 = 0x3118d0;
const TASK_3FC430: u32 = 0x3fc430;

/// `task_exit__14classGAME_TASKFv` at `0x143020` (3500 bytes), decomp `c_game_task/143020_task_exit.cpp`.
///
/// Leaves the game task: clears the pause flags, stops rumble and sound and
/// chains to the next task chosen by the exit mode.
pub fn task_exit_143020(g: &mut dyn Guest, p0: u32) {
    let m = &mut Mem::with_args(g, &[sx(p0)], &[]);
    task_exit(m, p0);
}

pub(super) fn run_143020(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let this = int.first().copied().unwrap_or(0) as u32;
    task_exit(m, this);
    (0, Ps2F32::ZERO)
}

fn chain(m: &mut Mem<'_>, task: u32) {
    m.call(TASK_CHAIN, &[sx(MAIN_TASK), sx(task)], &[]);
}

fn flag_clear(m: &mut Mem<'_>) {
    for a in CLEARED_FLAGS {
        m.w_u32(a, 0);
    }
}

/// Ends every BGM and sleeps the task until the fades are over.
fn bgm_end_wait(m: &mut Mem<'_>) {
    m.call(BGM_PLAY_END_ALL, &[sx(BGM_TASK), 1], &[Ps2F32::ONE]);
    while m.call(BGM_FADE_CK_ALL, &[sx(BGM_TASK)], &[]).0 != 0 {
        m.step();
        m.call(TASK_SLEEP, &[sx(MAIN_TASK), 1], &[]);
    }
}

/// Takes the next area over as the current one and tells the save data.
fn area_restore(m: &mut Mem<'_>) {
    m.w_u8(SAVE_AREA_FLAG, 0);
    let area = m.r_u16(AREA_NO_NEXT);
    let sub = m.r_u8(AREA_SUB_NEXT);
    let scene = m.r_i16(SCENE_NO);
    m.w_u16(AREA_NO, area);
    m.w_u8(AREA_SUB, sub);
    if scene >= 0 {
        let area = m.r_u16(AREA_NO);
        m.call(
            SET_SCENE_NO,
            &[sx(SAVEDATA), u64::from(area), u64::from(scene as u16)],
            &[],
        );
    }
}

fn area_sub_restore(m: &mut Mem<'_>) {
    let sub = m.r_u8(AREA_SUB_NEXT);
    m.w_u8(AREA_SUB, sub);
}

/// 0 for the main characters (kinds 0 and 3), else 1 for kind 1 and 2 for
/// the rest.
fn player_save_kind(m: &mut Mem<'_>) -> u8 {
    match (m.r_u16(PLAYER_STATE) >> 4) & 0xf {
        0 | 3 => 0,
        1 => 1,
        _ => 2,
    }
}

fn exit_to_title(m: &mut Mem<'_>, task: u32) {
    m.call(SECALL_CLEAR, &[1], &[]);
    bgm_end_wait(m);
    flag_clear(m);
    chain(m, task);
}

fn task_exit(m: &mut Mem<'_>, this: u32) {
    for i in 0..4 {
        m.w_u8(this.wrapping_add(i), 0);
    }
    // Four separate read-modify-writes of the volatile flag word.
    for bit in [0x0100_0000u32, 0x1000, 0x20, 0x800] {
        let flags = m.r_u32(SYS_FLAGS);
        m.w_u32(SYS_FLAGS, flags & !bit);
    }
    m.call(WORK_CLEAR, &[sx(WORK_MAN)], &[]);
    m.call(VIB_RESET, &[sx(PAD), 0], &[]);
    let area = m.r_u16(AREA_NO);
    let sub = m.r_u8(AREA_SUB);
    let mode = m.r_u8(EXIT_MODE);
    m.w_u16(AREA_NO_OLD, area);
    m.w_u8(AREA_SUB_OLD, sub);

    match mode {
        0 => exit_to_title(m, TASK_TITLE),
        9 => exit_to_title(m, TASK_CREDITS),
        2 => {
            let next = match m.r_u8(EXIT_SUB_MODE) {
                1 | 2 => TASK_21A7B0,
                _ => TASK_2F72B0,
            };
            flag_clear(m);
            chain(m, next);
        }
        3 => {
            area_restore(m);
            flag_clear(m);
            m.call(QUEUE_UPDATE, &[sx(MESSAGE), sx(u32::MAX), 0xff], &[]);
            chain(m, TASK_GAME);
        }
        5 => match m.r_u8(EXIT_SUB_MODE) {
            0 => {
                m.w_u8(SAVE_AREA_FLAG, 0);
                flag_clear(m);
                area_sub_restore(m);
                chain(m, TASK_30E3B0);
            }
            2 => {
                flag_clear(m);
                area_sub_restore(m);
                chain(m, TASK_336A90);
            }
            3 => {
                flag_clear(m);
                area_restore(m);
                chain(m, TASK_348BD0);
            }
            4 => {
                flag_clear(m);
                area_restore(m);
                chain(m, TASK_3641E0);
            }
            8 => {
                flag_clear(m);
                area_sub_restore(m);
                chain(m, TASK_3DDA90);
            }
            10 => {
                flag_clear(m);
                chain(m, TASK_3F87C0);
            }
            _ => {}
        },
        4 => {
            flag_clear(m);
            area_restore(m);
            chain(m, TASK_2ED3C0);
        }
        7 => {
            flag_clear(m);
            area_restore(m);
            chain(m, TASK_348BD0);
        }
        6 => {
            flag_clear(m);
            area_restore(m);
            chain(m, TASK_3118D0);
        }
        8 => {
            m.call(SEVOL_CLEAR, &[], &[]);
            if player_save_kind(m) == 0 {
                m.call(LOAD_RESTART_DATA, &[sx(RESTART_DATA)], &[]);
            } else {
                m.call(LOAD_CONTINUE_DATA, &[sx(CONTINUE_DATA)], &[]);
            }
            m.w_u8(WORLD_FLAG, 0);
            m.call(ENEMY_WORLD_INIT, &[sx(ENEMY_MAN)], &[]);
            m.call(WEAPON_WORLD_INIT, &[sx(WEAPON_MAN)], &[]);
            m.call(ALL_AREA_RESUME, &[sx(WORLD_ROUTE)], &[]);
            // Nothing to resume from: back to the title.
            let kind = player_save_kind(m);
            if (kind == 0 && m.r_i16(RESTART_SCENE) < 0)
                || (kind == 1 && m.r_i16(CONTINUE_SCENE) < 0)
            {
                exit_to_title(m, TASK_TITLE);
            } else {
                flag_clear(m);
                chain(m, TASK_GAME);
            }
        }
        13 => {
            bgm_end_wait(m);
            flag_clear(m);
            let kind = match m.r_u8(EXIT_SUB_MODE) {
                sub @ 2..=6 => sub - 1,
                _ => 0,
            };
            m.w_u8(OMAKE_KIND, kind);
            chain(m, TASK_3FC430);
        }
        _ => {}
    }
}
