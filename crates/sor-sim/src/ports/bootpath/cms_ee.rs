//! `cms_ee` functions on the boot path, written by hand.
//!
//! `Cms_PulSendData` raises a `break` exception when the send-data stack
//! underflows (`EeBreak()`, inline assembly in the decomp). The port stops
//! there with a panic, the value-level equivalent of the debugger trap.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// Interrupts off and on around the stack access (`DIntr`/`EIntr`).
const DINTR: u32 = 0x0011_8da0;
const EINTR: u32 = 0x0011_8df0;
/// `Cms_SendDataStack` (pointers) and its count `Cms_SendDataCnt`.
const SEND_DATA_STACK: u32 = 0x0052_4920;
const SEND_DATA_CNT: u32 = 0x004b_1ce4;

/// `Cms_PulSendData__Fv` at `0x27e670` (88 bytes): pops the top send-data
/// item.
pub fn cms_pul_send_data_27e670(m: &mut Mem<'_>) -> u32 {
    m.call(DINTR, &[], &[]);
    let next = m.r_i32(SEND_DATA_CNT).wrapping_sub(1);
    m.w_i32(SEND_DATA_CNT, next);
    if next < 0 {
        panic!("Cms_PulSendData: send-data stack underflow (EeBreak)");
    }
    let cnt = m.r_i32(SEND_DATA_CNT) as u32;
    let item = m.r_u32(SEND_DATA_STACK.wrapping_add(cnt << 2));
    m.call(EINTR, &[], &[]);
    item
}

pub(super) fn run_27e670(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    (sx(cms_pul_send_data_27e670(m)), Ps2F32::ZERO)
}
