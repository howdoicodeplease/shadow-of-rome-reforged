//! Hand ports of the `classSAVELOAD` screens the translator could not
//! draft: the system-save, save, load and boot flows.
//!
//! All four are step machines on `mRno0` that share most of their steps:
//! pause the game and load the screen, poll the memory cards and run the
//! current sub-step (or the current error step) through a table of
//! pointers to member functions, then fade out and let the game go on.
//!
//! The member-function tables are filled on first use from constants in
//! `.rodata`, and each entry is called through the compiler's helper at
//! [`PTMF_SCALL`]. That helper takes the table entry in `$t9`, which a
//! [`Guest`] call cannot carry; the call is made with `this`, the index
//! (which the original has in `$a1` at that point) and, as a third
//! argument, the entry's address (the original's `$t9`). The runtime
//! resolves the target from it; port-check compares only `$a0` and `$a1`
//! (the helper's entry in port-check's `CALLEE_SIGNATURES`).

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

// Callees.
/// The compiler's "call through pointer to member function" helper.
const PTMF_SCALL: u32 = 0x100390;
/// `classFADE_TASK::fade_in(ushort, uint, uint, uchar, uint)`.
const FADE_IN: u32 = 0x21e680;
/// `classFADE_TASK::fade_out(ushort, uint, uint, uchar, uint)`.
const FADE_OUT: u32 = 0x21e780;
/// `classVRAM::frame_free(uchar)`.
const FRAME_FREE: u32 = 0x12feb0;
/// `classVRAM::frame_init(uchar)`.
const FRAME_INIT: u32 = 0x12ffa0;
/// `classVRAM::get_tex_handle(uchar, uint)`.
const GET_TEX_HANDLE: u32 = 0x12f0a0;
/// `classRESOURCE::demo_data_load(uchar, uchar)`.
const DEMO_DATA_LOAD: u32 = 0x13c030;
/// `classRESOURCE::subscreen_data_load(uchar *, uchar, uchar)`.
const SUBSCREEN_DATA_LOAD: u32 = 0x13ba00;
/// `se_call(uint, uint, float *, uint, char, uchar)`.
const SE_CALL: u32 = 0x22ba60;
/// `classMEMCARD::mcd_sys_check(int, int)`.
const MCD_SYS_CHECK: u32 = 0x138a30;
/// `classSAVELOAD::disp()`.
const DISP: u32 = 0x33ce40;
/// `classTASK::sleep(uchar)`.
const TASK_SLEEP: u32 = 0x12e190;
/// `classSAVEDATA::set_save_point()`.
const SET_SAVE_POINT: u32 = 0x2f1a50;

// Global objects.
const FADE_TASK: u32 = 0x503b40;
const VRAM: u32 = 0x4ecd50;
const RESOURCE: u32 = 0x4bf9c0;
const MEMCARD: u32 = 0x4be5b0;
const TASK: u32 = 0x4bd720;
const SAVEDATA: u32 = 0x551c00;
const PAD_ON: u32 = 0x4bd310;
const PAD_TRG: u32 = 0x4bd318;
const PAD_REP: u32 = 0x4bd31c;
const MEMCARD_BUSY: u32 = MEMCARD + 0x1;
const MEMCARD_SLOT_STATE: u32 = MEMCARD + 0x288;
const MEMCARD_SLOT_SIZE: u32 = 116;
const MESSAGE_FLAG: u32 = 0x4f5742;
const MESSAGE_REQ: u32 = 0x4f579c;
// classSYSTEM
const SYSTEM_FLG: u32 = 0x4ea168;
const STATUS_FLG: u32 = 0x4ea16c;
const STOP_FLG: u32 = 0x4ea170;
const STOP_SET: u32 = 0x4ea184;

const FLG_SAVELOAD: u32 = 0x2000_0000;
const FLG_SAVING: u32 = 0x1000;
const FLG_8000: u32 = 0x8000;
const FLG_10000: u32 = 0x1_0000;
const STOP_SAVELOAD: u32 = 0xffe0_0000;
const STATUS_SAVELOAD: u32 = 0x0400_0000;

// Work buffers the card data is assembled in.
const TMP_SYSTEM_DATA: u32 = 0x55b930;
const TMP_INDEX_DATA: u32 = 0x55c160;
const TMP_USER_DATA: u32 = 0x55c360;
const SYSTEM_DATA_SIZE: u32 = 0x824;
const INDEX_DATA_SIZE: u32 = 0x200;
const USER_DATA_SIZE: u32 = 0x1380;

/// Where the screen's resources are loaded.
const SAVELOAD_WORK_ADR: u32 = 0xb3_0000;
const VRAM_FRAME: u64 = 9;
const TEX_KIND: u64 = 0xb23;
const SE_OPEN: u64 = 0x700_0400;
const SE_CLOSE: u64 = 0x800_0400;
const FADE_COLOUR: u64 = 0xff_fffd;

// Step tables: 12-byte pointers to member functions, copied from constants
// kept 16 bytes apart.
const STEP_SIZE: u32 = 12;
const STEP_CONST_STRIDE: u32 = 16;
const ERROR_STEPS: u32 = 0x55d790;
const ERROR_STEPS_READY: u32 = 0x4b1e6c;
const NULL_STEP_CONST: u32 = 0x4b21d0;
const ERROR_STEP_CONSTS: u32 = 0x46f860;

/// The sub-steps of one flow.
struct Steps {
    table: u32,
    ready: u32,
    consts: u32,
    count: u32,
}

const SYS_SAVE_STEPS: Steps = Steps {
    table: 0x55d760,
    ready: 0x4b1e68,
    consts: 0x46f830,
    count: 3,
};
const SAVE_STEPS: Steps = Steps {
    table: 0x55d730,
    ready: 0x4b1e64,
    consts: 0x46f800,
    count: 3,
};
const LOAD_STEPS: Steps = Steps {
    table: 0x55d700,
    ready: 0x4b1e60,
    consts: 0x46f7d0,
    count: 3,
};
const BOOT_STEPS: Steps = Steps {
    table: 0x55d6e0,
    ready: 0x4b1e5c,
    consts: 0x46f7b0,
    count: 2,
};

// classSAVELOAD
const RNO0: u32 = 0x0;
const RNO1: u32 = 0x1;
const RNO2: u32 = 0x2;
const RNO3: u32 = 0x3;
const DISP_RNO: u32 = 0x5;
const STATUS: u32 = 0x6;
const DISP_STATUS: u32 = 0x9;
const ERR_PROC_FLAG: u32 = 0xa;
const CHECK_SLOT: u32 = 0xb;
const PROCESS_ID: u32 = 0x12;
const ERR_NO: u32 = 0x14;
const MSG_TIMER: u32 = 0x16;
const EXIT_FLAG: u32 = 0x1a;
const TEX_HANDLE: u32 = 0x1c;
const THIS_PAD_TRG: u32 = 0x24;
const THIS_PAD_REP: u32 = 0x28;
const THIS_PAD_ON: u32 = 0x2c;
const ICON_DATA_CNT: u32 = 0x4a;
const ACCESS_COMPLITE: u32 = 0x4b;
const SAVELOAD_ADR: u32 = 0x4c;
const SYS_SAVE_COMP_FLAG: u32 = 0x52;
const SAVE_TYPE: u32 = 0x53;
const RESOURCE_ADR: u32 = 0x54;
const RESOURCE_COUNT: u32 = 0x5c;
const SYSTEM_DATA: u32 = 0x84;
const SYSTEM_DATA_FILE_NO: u32 = 0x886;
const INDEX_DATA: u32 = 0x8a8;
const USER_DATA: u32 = 0xca8;

fn first_arg(int: &[u64]) -> u32 {
    int.first().copied().unwrap_or(0) as u32
}

fn latch_pad(m: &mut Mem<'_>, this: u32) {
    let trg = m.r_u32(PAD_TRG);
    m.w_u32(this.wrapping_add(THIS_PAD_TRG), trg);
    let rep = m.r_u32(PAD_REP);
    m.w_u32(this.wrapping_add(THIS_PAD_REP), rep);
    let on = m.r_u32(PAD_ON);
    m.w_u32(this.wrapping_add(THIS_PAD_ON), on);
}

fn next_step(m: &mut Mem<'_>, this: u32, rno0: u8) {
    m.w_u8(this.wrapping_add(RNO0), rno0.wrapping_add(1));
}

/// The fields every flow resets when it starts.
fn reset(m: &mut Mem<'_>, this: u32, status: u8) {
    m.w_u8(this.wrapping_add(DISP_RNO), 0);
    m.w_u8(this.wrapping_add(RNO3), 0);
    m.w_u8(this.wrapping_add(RNO2), 0);
    m.w_u8(this.wrapping_add(RNO1), 0);
    m.w_u8(this.wrapping_add(STATUS), status);
    m.w_u8(this.wrapping_add(CHECK_SLOT), 0);
    m.w_u16(this.wrapping_add(EXIT_FLAG), 0);
    m.w_u8(this.wrapping_add(ERR_PROC_FLAG), 0);
    m.w_u8(this.wrapping_add(ICON_DATA_CNT), 0);
}

fn clear(m: &mut Mem<'_>, addr: u32, len: u32) {
    for i in 0..len {
        m.w_u8(addr.wrapping_add(i), 0);
    }
}

fn clear_work_buffers(m: &mut Mem<'_>) {
    clear(m, TMP_SYSTEM_DATA, SYSTEM_DATA_SIZE);
    clear(m, TMP_INDEX_DATA, INDEX_DATA_SIZE);
    clear(m, TMP_USER_DATA, USER_DATA_SIZE);
}

/// Stops the game behind the screen; `saving` also sets the saving flag.
fn pause_game(m: &mut Mem<'_>, saving: bool) {
    let system = m.r_u32(SYSTEM_FLG) | FLG_SAVELOAD;
    let stop1 = m.r_u32(STOP_FLG + 4) | STOP_SAVELOAD;
    let stop0 = m.r_u32(STOP_FLG) | STOP_SAVELOAD;
    let set1 = m.r_u32(STOP_SET + 4) & !FLG_SAVELOAD;
    let set2 = m.r_u32(STOP_SET + 8);
    let set3 = m.r_u32(STOP_SET + 12);
    let set4 = m.r_u32(STOP_SET + 16);
    m.w_u32(SYSTEM_FLG, system);
    m.w_u32(STOP_FLG + 4, stop1);
    m.w_u32(STOP_FLG, stop0);
    m.w_u32(STOP_SET + 4, set1);
    if saving {
        let system = m.r_u32(SYSTEM_FLG) | FLG_SAVING;
        let set1 = m.r_u32(STOP_SET + 4);
        m.w_u32(SYSTEM_FLG, system);
        m.w_u32(STOP_SET, set1 | set2 | set3 | set4);
    } else {
        let set1 = m.r_u32(STOP_SET + 4);
        m.w_u32(STOP_SET, set1 | set2 | set3 | set4);
    }
}

/// Lets the game run again; also clears `system_flags` if there are any.
fn resume_game(m: &mut Mem<'_>, system_flags: u32) {
    let stop1 = m.r_u32(STOP_FLG + 4) & 0x1f_ffff;
    let stop2 = m.r_u32(STOP_FLG + 8);
    let stop3 = m.r_u32(STOP_FLG + 12);
    let stop4 = m.r_u32(STOP_FLG + 16);
    let status = m.r_u32(STATUS_FLG) & !STATUS_SAVELOAD;
    let system = (system_flags != 0).then(|| m.r_u32(SYSTEM_FLG) & !system_flags);
    m.w_u32(STOP_FLG + 4, stop1);
    let stop1 = m.r_u32(STOP_FLG + 4);
    m.w_u32(STATUS_FLG, status);
    if let Some(system) = system {
        m.w_u32(SYSTEM_FLG, system);
    }
    m.w_u32(STOP_FLG, stop1 | stop2 | stop3 | stop4);
}

fn clear_system_flag(m: &mut Mem<'_>, flag: u32) {
    let system = m.r_u32(SYSTEM_FLG);
    m.w_u32(SYSTEM_FLG, system & !flag);
}

fn fade(m: &mut Mem<'_>, direction: u32, frames: u64) {
    m.call(
        direction,
        &[sx(FADE_TASK), frames, 0, 0, 0, FADE_COLOUR],
        &[],
    );
}

fn se_call(m: &mut Mem<'_>, this: u32, sound: u64) {
    m.call(SE_CALL, &[sound, sx(this), 0, 0, 0, 0], &[]);
}

fn disp(m: &mut Mem<'_>, this: u32) {
    m.call(DISP, &[sx(this)], &[]);
}

/// Gets VRAM frame 9 ready and starts loading the screen's data.
fn load_screen(m: &mut Mem<'_>, this: u32, demo_data: u64) {
    m.call(FRAME_FREE, &[sx(VRAM), VRAM_FRAME], &[]);
    m.call(FRAME_INIT, &[sx(VRAM), VRAM_FRAME], &[]);
    m.w_u32(this.wrapping_add(SAVELOAD_ADR), SAVELOAD_WORK_ADR);
    m.call(DEMO_DATA_LOAD, &[sx(RESOURCE), 6, demo_data], &[]);
    m.call(DEMO_DATA_LOAD, &[sx(RESOURCE), 6, 2], &[]);
}

/// Step 1 of the menu flows: the loaded data becomes textures and the
/// screen fades in.
fn open_screen(m: &mut Mem<'_>, this: u32, rno0: u8) {
    next_step(m, this, rno0);
    for i in 0..2u32 {
        let data = m.r_u32(this.wrapping_add(RESOURCE_ADR + 4 * i));
        m.call(
            SUBSCREEN_DATA_LOAD,
            &[sx(RESOURCE), sx(data), 0xb, u64::from(i)],
            &[],
        );
    }
    for i in 0..2u32 {
        let (handle, _) = m.call(
            GET_TEX_HANDLE,
            &[sx(VRAM), VRAM_FRAME, TEX_KIND | u64::from(i) << 16],
            &[],
        );
        m.w_u32(this.wrapping_add(TEX_HANDLE + 4 * i), handle as u32);
    }
    se_call(m, this, SE_OPEN);
    fade(m, FADE_IN, 20);
}

fn tick_message_timer(m: &mut Mem<'_>, this: u32) {
    let timer = m.r_i16(this.wrapping_add(MSG_TIMER));
    if timer != 0 {
        m.w_i16(this.wrapping_add(MSG_TIMER), timer.wrapping_sub(1));
    }
}

/// Polls one memory card slot and moves on to the other.
fn check_card(m: &mut Mem<'_>, this: u32) {
    let slot = m.r_u8(this.wrapping_add(CHECK_SLOT));
    let (result, _) = m.call(MCD_SYS_CHECK, &[sx(MEMCARD), u64::from(slot), 0], &[]);
    let state = match result as i64 {
        -2 | -1 => 1,
        0 | 1 => 0,
        _ => u32::MAX,
    };
    let slot = u32::from(m.r_u8(this.wrapping_add(CHECK_SLOT)));
    m.w_u32(MEMCARD_SLOT_STATE + slot * MEMCARD_SLOT_SIZE, state);
    let slot = m.r_u8(this.wrapping_add(CHECK_SLOT));
    m.w_u8(this.wrapping_add(CHECK_SLOT), slot ^ 1);
}

fn copy_step(m: &mut Mem<'_>, dst: u32, src: u32) {
    for word in 0..STEP_SIZE / 4 {
        let v = m.r_u32(src + 4 * word);
        m.w_u32(dst + 4 * word, v);
    }
}

/// `(this->*table[index])()`; `index` as the register holds it.
fn call_step(m: &mut Mem<'_>, this: u32, table: u32, index: u64) {
    let entry = table.wrapping_add((index as u32).wrapping_mul(STEP_SIZE));
    m.call(PTMF_SCALL, &[sx(this), index, sx(entry)], &[]);
}

/// Runs the current sub-step of a flow.
fn run_step(m: &mut Mem<'_>, this: u32, steps: &Steps, restart_on_card_change: bool) {
    if m.r_i8(steps.ready) == 0 {
        for i in 0..steps.count {
            copy_step(
                m,
                steps.table + STEP_SIZE * i,
                steps.consts + STEP_CONST_STRIDE * i,
            );
        }
        m.w_u8(steps.ready, 1);
    }
    if restart_on_card_change {
        // A card that changed while nothing is in progress starts the
        // flow over.
        for slot in 0..2 {
            if m.r_u32(MEMCARD_SLOT_STATE + slot * MEMCARD_SLOT_SIZE) == 1
                && m.r_i16(this.wrapping_add(PROCESS_ID)) == 0
            {
                m.w_u8(this.wrapping_add(RNO2), 0);
                m.w_u8(this.wrapping_add(RNO1), 0);
            }
        }
    }
    let rno1 = m.r_u8(this.wrapping_add(RNO1));
    call_step(m, this, steps.table, u64::from(rno1));
}

/// Runs the current error step.
fn run_error_step(m: &mut Mem<'_>, this: u32) {
    if m.r_i8(ERROR_STEPS_READY) == 0 {
        copy_step(m, ERROR_STEPS, NULL_STEP_CONST);
        for i in 0..7 {
            copy_step(
                m,
                ERROR_STEPS + STEP_SIZE * (i + 1),
                ERROR_STEP_CONSTS + STEP_CONST_STRIDE * i,
            );
        }
        m.w_u8(ERROR_STEPS_READY, 1);
    }
    let err_no = m.r_i16(this.wrapping_add(ERR_NO));
    call_step(m, this, ERROR_STEPS, err_no as i64 as u64);
}

/// Step 2 of the menu flows: the screen itself.
fn run_screen(m: &mut Mem<'_>, this: u32, steps: &Steps) {
    tick_message_timer(m, this);
    if m.r_u8(MEMCARD_BUSY) == 0 && m.r_u8(this.wrapping_add(ACCESS_COMPLITE)) == 0 {
        check_card(m, this);
    }
    if m.r_u8(this.wrapping_add(ERR_PROC_FLAG)) == 0 {
        run_step(m, this, steps, true);
    } else {
        run_error_step(m, this);
    }
    disp(m, this);
}

fn request_message_close(m: &mut Mem<'_>) {
    if m.r_i16(MESSAGE_FLAG) != 0 {
        m.w_u32(MESSAGE_REQ, 1);
    }
}

/// Step 4 of the menu flows: the last frame of the screen.
fn close_screen(m: &mut Mem<'_>, this: u32, saving: bool) {
    disp(m, this);
    request_message_close(m);
    m.call(TASK_SLEEP, &[sx(TASK), 2], &[]);
    let rno0 = m.r_u8(this.wrapping_add(RNO0));
    m.w_u8(this.wrapping_add(RNO0), rno0.wrapping_add(1));
    clear_system_flag(m, FLG_SAVELOAD);
    if saving {
        clear_system_flag(m, FLG_10000);
    }
    clear_system_flag(m, FLG_8000);
}

fn rewind(m: &mut Mem<'_>, this: u32) {
    m.w_u8(this.wrapping_add(RNO3), 0);
    m.w_u8(this.wrapping_add(RNO2), 0);
    m.w_u8(this.wrapping_add(RNO1), 0);
    m.w_u8(this.wrapping_add(RNO0), 0);
}

/// Step 5 of the menu flows: back to the game.
fn finish(m: &mut Mem<'_>, this: u32, system_flags: u32) {
    rewind(m, this);
    resume_game(m, system_flags);
    m.call(FRAME_FREE, &[sx(VRAM), VRAM_FRAME], &[]);
    fade(m, FADE_IN, 20);
}

/// `sys_save__13classSAVELOADFv` at `0x341750` (2376 bytes), decomp `c_saveload/341750_sys_save.cpp`.
///
/// One frame of the system-data save screen; 1 once it has closed.
pub fn sys_save_341750(g: &mut dyn Guest, p0: u32) -> i32 {
    let m = &mut Mem::new(g);
    sys_save(m, p0)
}

pub(super) fn run_341750(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let done = sys_save(m, first_arg(int));
    (done as i64 as u64, Ps2F32::ZERO)
}

fn sys_save(m: &mut Mem<'_>, this: u32) -> i32 {
    latch_pad(m, this);
    let rno0 = m.r_u8(this.wrapping_add(RNO0));
    match rno0 {
        0 => {
            next_step(m, this, rno0);
            reset(m, this, 3);
            m.w_u8(this.wrapping_add(ACCESS_COMPLITE), 0);
            m.w_u8(this.wrapping_add(SYS_SAVE_COMP_FLAG), 0);
            m.w_u8(this.wrapping_add(DISP_STATUS), 0);
            m.w_u8(this.wrapping_add(RESOURCE_COUNT), 0);
            clear_work_buffers(m);
            pause_game(m, false);
            fade(m, FADE_OUT, 1);
            clear_system_flag(m, FLG_8000);
            load_screen(m, this, 1);
        }
        1 => open_screen(m, this, rno0),
        2 => run_screen(m, this, &SYS_SAVE_STEPS),
        3 => {
            next_step(m, this, rno0);
            fade(m, FADE_OUT, 20);
            se_call(m, this, SE_CLOSE);
            disp(m, this);
        }
        4 => close_screen(m, this, false),
        5 => {
            finish(m, this, 0);
            return 1;
        }
        _ => {}
    }
    0
}

/// `save__13classSAVELOADFUc` at `0x342dd0` (2484 bytes), decomp `c_saveload/342dd0_save.cpp`.
///
/// One frame of the save screen; 1 once it has closed. `save_type` 0 is a
/// save the player asked for: the save point is recorded first.
pub fn save_342dd0(g: &mut dyn Guest, p0: u32, p1: u8) -> i32 {
    let m = &mut Mem::new(g);
    save(m, p0, p1)
}

pub(super) fn run_342dd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let save_type = int.get(1).copied().unwrap_or(0) as u8;
    let m = &mut Mem::with_args(g, int, float);
    let done = save(m, first_arg(int), save_type);
    (done as i64 as u64, Ps2F32::ZERO)
}

fn save(m: &mut Mem<'_>, this: u32, save_type: u8) -> i32 {
    latch_pad(m, this);
    let rno0 = m.r_u8(this.wrapping_add(RNO0));
    match rno0 {
        0 => {
            next_step(m, this, rno0);
            reset(m, this, 2);
            m.w_u8(this.wrapping_add(SAVE_TYPE), save_type);
            m.w_u8(this.wrapping_add(ACCESS_COMPLITE), 0);
            m.w_u8(this.wrapping_add(DISP_STATUS), 0);
            m.w_u8(this.wrapping_add(RESOURCE_COUNT), 0);
            clear_work_buffers(m);
            pause_game(m, true);
            fade(m, FADE_OUT, 1);
            if save_type == 0 {
                m.call(SET_SAVE_POINT, &[sx(SAVEDATA)], &[]);
            }
            clear_system_flag(m, FLG_8000);
            load_screen(m, this, 0);
        }
        1 => open_screen(m, this, rno0),
        2 => run_screen(m, this, &SAVE_STEPS),
        3 => {
            next_step(m, this, rno0);
            se_call(m, this, SE_CLOSE);
            fade(m, FADE_OUT, 20);
            disp(m, this);
        }
        4 => close_screen(m, this, true),
        5 => {
            finish(m, this, FLG_SAVING);
            return 1;
        }
        _ => {}
    }
    0
}

/// `load__13classSAVELOADFv` at `0x344440` (2448 bytes), decomp `c_saveload/344440_load.cpp`.
///
/// One frame of the load screen; `mExit_flag` once it has closed.
pub fn load_344440(g: &mut dyn Guest, p0: u32) -> i32 {
    let m = &mut Mem::new(g);
    load(m, p0)
}

pub(super) fn run_344440(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let exit = load(m, first_arg(int));
    (exit as i64 as u64, Ps2F32::ZERO)
}

fn load(m: &mut Mem<'_>, this: u32) -> i32 {
    latch_pad(m, this);
    let rno0 = m.r_u8(this.wrapping_add(RNO0));
    match rno0 {
        0 => {
            next_step(m, this, rno0);
            reset(m, this, 1);
            m.w_u8(this.wrapping_add(ACCESS_COMPLITE), 0);
            m.w_u8(this.wrapping_add(DISP_STATUS), 0);
            m.w_u8(this.wrapping_add(RESOURCE_COUNT), 0);
            clear_work_buffers(m);
            pause_game(m, true);
            fade(m, FADE_OUT, 1);
            clear_system_flag(m, FLG_8000);
            load_screen(m, this, 0);
        }
        1 => open_screen(m, this, rno0),
        2 => run_screen(m, this, &LOAD_STEPS),
        3 => {
            next_step(m, this, rno0);
            fade(m, FADE_OUT, 20);
            se_call(m, this, SE_CLOSE);
            disp(m, this);
        }
        4 => close_screen(m, this, true),
        5 => {
            finish(m, this, FLG_SAVING);
            return i32::from(m.r_i16(this.wrapping_add(EXIT_FLAG)));
        }
        _ => {}
    }
    0
}

/// `boot__13classSAVELOADFv` at `0x345a80` (2392 bytes), decomp `c_saveload/345a80_boot.cpp`.
///
/// One frame of the memory card check at boot; 1 once it is over. It has
/// no screen of its own: no textures, no `disp`.
pub fn boot_345a80(g: &mut dyn Guest, p0: u32) -> i32 {
    let m = &mut Mem::new(g);
    boot(m, p0)
}

pub(super) fn run_345a80(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let done = boot(m, first_arg(int));
    (done as i64 as u64, Ps2F32::ZERO)
}

fn boot(m: &mut Mem<'_>, this: u32) -> i32 {
    latch_pad(m, this);
    let rno0 = m.r_u8(this.wrapping_add(RNO0));
    match rno0 {
        0 => {
            next_step(m, this, rno0);
            reset(m, this, 0);
            m.w_u8(this.wrapping_add(RESOURCE_COUNT), 0);
            clear_work_buffers(m);
            clear(m, this.wrapping_add(SYSTEM_DATA), SYSTEM_DATA_SIZE);
            clear(m, this.wrapping_add(INDEX_DATA), INDEX_DATA_SIZE);
            clear(
                m,
                this.wrapping_add(INDEX_DATA + INDEX_DATA_SIZE),
                INDEX_DATA_SIZE,
            );
            clear(m, this.wrapping_add(USER_DATA), USER_DATA_SIZE);
            m.w_u8(this.wrapping_add(SYSTEM_DATA_FILE_NO), 0xff);
            pause_game(m, true);
            clear_system_flag(m, FLG_8000);
            load_screen(m, this, 0);
            fade(m, FADE_IN, 1);
        }
        1 => {
            tick_message_timer(m, this);
            if m.r_u8(MEMCARD_BUSY) == 0 {
                check_card(m, this);
            }
            if m.r_u8(this.wrapping_add(ERR_PROC_FLAG)) == 0 {
                run_step(m, this, &BOOT_STEPS, false);
            } else {
                run_error_step(m, this);
            }
        }
        2 => {
            fade(m, FADE_OUT, 1);
            rewind(m, this);
            request_message_close(m);
            resume_game(m, FLG_SAVELOAD);
            clear_system_flag(m, FLG_8000);
            clear_system_flag(m, FLG_SAVING);
            m.call(FRAME_FREE, &[sx(VRAM), VRAM_FRAME], &[]);
            return 1;
        }
        _ => {}
    }
    0
}
