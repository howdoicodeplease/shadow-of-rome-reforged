//! Hand ports of `c_task` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// Kernel calls the task manager makes.
const CREATE_THREAD: u32 = 0x0010_eae0;
const START_THREAD: u32 = 0x0010_fe20;
const WAKEUP_THREAD: u32 = 0x0010_ec10;
const SIGNAL_SEMA: u32 = 0x0010_ed20;
const TERMINATE_THREAD: u32 = 0x0010_eb30;
const DELETE_THREAD: u32 = 0x0010_eaf0;

/// `TASK_WORK` (0x40 bytes): thread id, state, wait count, thread parameters.
const TW_SIZE: u32 = 0x40;
const TW_THREAD_ID: u32 = 0x0;
const TW_STAT: u32 = 0x4;
const TW_WAIT: u32 = 0x5;
const TW_PARAM: u32 = 0x10;
/// `classTASK`: six slots, then the current slot and the semaphore id.
const TASK_SLOTS: u32 = 6;
const CUR: u32 = 0x180;
const SEMA_ID: u32 = 0x19c;

/// Task states.
const STAT_FREE: u8 = 0;
const STAT_SLEEP: u8 = 1;
const STAT_NEW: u8 = 2;
const STAT_END: u8 = 4;
const STAT_DONE: u8 = 0x7f;

/// `manager__9classTASKFv` at `0x12e230` (256 bytes), decomp `c_task/12e230_manager.cpp`.
pub fn manager_12e230(g: &mut dyn Guest, p0: u32) {
    let r = run_12e230(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_12e230(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    manager(m, this);
    (0, Ps2F32::ZERO)
}

fn thread_id(m: &mut Mem<'_>, tw: u32) -> u64 {
    sx(m.r_u32(tw.wrapping_add(TW_THREAD_ID)))
}

/// Where [`manager_from`] picks up: the top of a slot, or just after one
/// of its kernel calls returned (a snapshot resume: the main thread can
/// park in any of them while the thread it started, woke or signalled
/// runs).
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Top,
    Created(u64),
    Started,
    Woken,
    Signalled,
    Terminated,
    Deleted,
}

fn manager(m: &mut Mem<'_>, this: u32) {
    manager_from(m, this, this, At::Top);
}

/// The manager's loop over its slots, from slot `tw` at `at`.
fn manager_from(m: &mut Mem<'_>, this: u32, mut tw: u32, mut at: At) {
    let end = this.wrapping_add(TASK_SLOTS * TW_SIZE);
    loop {
        let mut finish = false;
        if at == At::Top {
            m.w_u32(this.wrapping_add(CUR), tw);
            let stat = m.r_u8(tw.wrapping_add(TW_STAT));
            finish = match stat {
                STAT_NEW => {
                    let (id, _) = m.call(CREATE_THREAD, &[sx(tw.wrapping_add(TW_PARAM))], &[]);
                    at = At::Created(id);
                    false
                }
                STAT_SLEEP => {
                    let wait = m.r_u8(tw.wrapping_add(TW_WAIT)).wrapping_sub(1);
                    m.w_u8(tw.wrapping_add(TW_WAIT), wait);
                    if wait == 0 {
                        let id = thread_id(m, tw);
                        m.call(WAKEUP_THREAD, &[id], &[]);
                        at = At::Woken;
                    }
                    false
                }
                STAT_END => true,
                _ => false,
            };
        }
        if let At::Created(id) = at {
            m.w_u32(tw.wrapping_add(TW_THREAD_ID), id as u32);
            let id = thread_id(m, tw);
            m.call(START_THREAD, &[id, 0], &[]);
            at = At::Started;
        }
        if matches!(at, At::Started | At::Woken) {
            finish = true;
        }
        if finish {
            m.w_u8(tw.wrapping_add(TW_STAT), STAT_DONE);
            let sema = sx(m.r_u32(this.wrapping_add(SEMA_ID)));
            m.call(SIGNAL_SEMA, &[sema], &[]);
            at = At::Signalled;
        }
        if matches!(at, At::Top | At::Signalled) {
            let stat = m.r_u8(tw.wrapping_add(TW_STAT));
            if stat == STAT_DONE || stat == STAT_NEW {
                if stat == STAT_DONE {
                    m.w_u8(tw.wrapping_add(TW_STAT), STAT_FREE);
                }
                let id = thread_id(m, tw);
                m.call(TERMINATE_THREAD, &[id], &[]);
                at = At::Terminated;
            }
        }
        if at == At::Terminated {
            let id = thread_id(m, tw);
            m.call(DELETE_THREAD, &[id], &[]);
        }
        at = At::Top;
        tw = tw.wrapping_add(TW_SIZE);
        if tw >= end {
            break;
        }
    }
}

/// Snapshot resume of the manager parked in kernel call `callee`: the
/// slot it was on is in `classTASK` (+0x180, written before each slot).
fn resume(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32], callee: u32) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    let tw = m.r_u32(this.wrapping_add(CUR));
    let (r, _) = m.resume_call();
    let at = match callee {
        CREATE_THREAD => At::Created(r),
        START_THREAD => At::Started,
        WAKEUP_THREAD => At::Woken,
        SIGNAL_SEMA => At::Signalled,
        TERMINATE_THREAD => At::Terminated,
        _ => At::Deleted,
    };
    manager_from(m, this, tw, at);
    (0, Ps2F32::ZERO)
}

pub(crate) fn resume_12e230_create(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    resume(g, int, float, CREATE_THREAD)
}
pub(crate) fn resume_12e230_start(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    resume(g, int, float, START_THREAD)
}
pub(crate) fn resume_12e230_wakeup(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    resume(g, int, float, WAKEUP_THREAD)
}
pub(crate) fn resume_12e230_signal(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    resume(g, int, float, SIGNAL_SEMA)
}
pub(crate) fn resume_12e230_terminate(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    resume(g, int, float, TERMINATE_THREAD)
}
pub(crate) fn resume_12e230_delete(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    resume(g, int, float, DELETE_THREAD)
}

/// The manager's kernel calls, by address, with their resume variants
/// (added to the generated table by [`crate::resume::lookup`]).
pub(crate) const MANAGER: u32 = 0x0012_e230;
pub(crate) static MANAGER_RESUME: &[(u32, crate::gen::GenFn)] = &[
    (CREATE_THREAD, resume_12e230_create),
    (START_THREAD, resume_12e230_start),
    (WAKEUP_THREAD, resume_12e230_wakeup),
    (SIGNAL_SEMA, resume_12e230_signal),
    (TERMINATE_THREAD, resume_12e230_terminate),
    (DELETE_THREAD, resume_12e230_delete),
];
