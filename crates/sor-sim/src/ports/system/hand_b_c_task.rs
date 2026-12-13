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

fn manager(m: &mut Mem<'_>, this: u32) {
    let end = this.wrapping_add(TASK_SLOTS * TW_SIZE);
    let mut tw = this;
    loop {
        m.w_u32(this.wrapping_add(CUR), tw);
        let stat = m.r_u8(tw.wrapping_add(TW_STAT));
        let finish = match stat {
            STAT_NEW => {
                let (id, _) = m.call(CREATE_THREAD, &[sx(tw.wrapping_add(TW_PARAM))], &[]);
                m.w_u32(tw.wrapping_add(TW_THREAD_ID), id as u32);
                let id = thread_id(m, tw);
                m.call(START_THREAD, &[id, 0], &[]);
                true
            }
            STAT_SLEEP => {
                let wait = m.r_u8(tw.wrapping_add(TW_WAIT)).wrapping_sub(1);
                m.w_u8(tw.wrapping_add(TW_WAIT), wait);
                if wait == 0 {
                    let id = thread_id(m, tw);
                    m.call(WAKEUP_THREAD, &[id], &[]);
                }
                wait == 0
            }
            STAT_END => true,
            _ => false,
        };
        if finish {
            m.w_u8(tw.wrapping_add(TW_STAT), STAT_DONE);
            let sema = sx(m.r_u32(this.wrapping_add(SEMA_ID)));
            m.call(SIGNAL_SEMA, &[sema], &[]);
        }
        let stat = m.r_u8(tw.wrapping_add(TW_STAT));
        if stat == STAT_DONE || stat == STAT_NEW {
            if stat == STAT_DONE {
                m.w_u8(tw.wrapping_add(TW_STAT), STAT_FREE);
            }
            let id = thread_id(m, tw);
            m.call(TERMINATE_THREAD, &[id], &[]);
            let id = thread_id(m, tw);
            m.call(DELETE_THREAD, &[id], &[]);
        }
        tw = tw.wrapping_add(TW_SIZE);
        if tw >= end {
            break;
        }
    }
}
